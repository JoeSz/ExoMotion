//! Subtitles that this program draws itself, through mpv: on a box with round corners, which mpv does not have, and the sample beside the panel for their look.
//! With such a box also where one is in the film, at the upper right.
//! Otherwise mpv writes them, and here is nothing to do. (Those with a look of their own, .ass, and those that are pictures are always left to mpv.)
//!
//! It works on a thread of its own: how wide a line is only mpv knows, and the window must never wait for mpv.
use crate::subtitles::{Frame, SubtitleLook, MARGIN, WHOLE};
use std::sync::{Condvar, Mutex};

/// Of the width: so wide a line may be.
const WIDEST: f64 = 0.94;

/// Width and height of the picture, as `osd-overlay` wants them.
pub type Size = (String, String);

/// What the window knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub look: SubtitleLook,
    /// As `sub-pos` of mpv.
    pub place: i32,
    pub frame: Frame,
    /// The middle and the width of the picture, in parts of the height of what mpv draws on.
    pub middle: f64,
    pub wide: f64,
    /// Shown instead of subtitles.
    pub sample: Option<String>,
    /// The time at the upper right: its text, and its right and its upper edge, in a picture that is 720 high.
    pub clock: Option<(String, f64, f64)>,
    /// The subtitles, and the second ones above, are drawn here.
    pub own: [bool; 2],
}

#[derive(Default)]
struct Now {
    scene: Option<Scene>,
    texts: [String; 2],
    news: bool,
    over: bool,
}

#[derive(Default)]
pub struct Painter {
    now: Mutex<Now>,
    news: Condvar,
}

impl Painter {
    fn change(&self, what: impl FnOnce(&mut Now) -> bool) {
        let mut now = self.now.lock().unwrap_or_else(|err| err.into_inner());
        if what(&mut now) {
            now.news = true;
            self.news.notify_one();
        }
    }

    pub fn show(&self, scene: Scene) {
        self.change(|now| {
            let new = now.scene.as_ref() != Some(&scene);
            now.scene = Some(scene);
            new
        });
    }

    /// What the subtitles say now, as mpv gives it with the marks of .ass (`sub-text/ass`). `second`: the ones above.
    pub fn says(&self, second: bool, text: &str) {
        self.change(|now| {
            let old = &mut now.texts[usize::from(second)];
            let new = *old != text;
            *old = text.into();
            new
        });
    }

    pub fn end(&self) {
        self.change(|now| {
            now.over = true;
            true
        });
    }

    /// Waits for something new; the lines for `osd-overlay`, and what they are measured in. `None`: it is over. `width`: how wide such a line is.
    pub fn wait(&self, width: &mut dyn FnMut(&str, &Size) -> Option<f64>) -> Option<(String, Size)> {
        let mut now = self.now.lock().unwrap_or_else(|err| err.into_inner());
        while !now.news {
            now = self.news.wait(now).unwrap_or_else(|err| err.into_inner());
        }
        now.news = false;
        if now.over {
            return None;
        }
        let (scene, texts) = (now.scene.clone(), now.texts.clone());
        // (Not while it is locked: `width` waits for mpv.)
        drop(now);
        let Some(scene) = scene else { return Some(Default::default()) };
        let size = (format!("{:.0}", scene.wide * WHOLE), format!("{WHOLE:.0}"));
        Some((lines(&scene, &texts, &mut |line| width(line, &size)), size))
    }
}

fn lines(scene: &Scene, texts: &[String; 2], width: &mut dyn FnMut(&str) -> Option<f64>) -> String {
    let mut all = Vec::new();
    if let Some((text, right, top)) = &scene.clock {
        block(scene, text, Place::Corner(*right, *top), width, &mut all);
    }
    if let Some(sample) = &scene.sample {
        block(scene, &sample.replace('\n', "\\N"), Place::Below, width, &mut all);
        return all.join("\n");
    }
    for (at, text) in texts.iter().enumerate() {
        if scene.own[at] && !text.trim().is_empty() {
            block(scene, text, if at == 1 { Place::Above } else { Place::Below }, width, &mut all);
        }
    }
    all.join("\n")
}

/// The pieces of a line: the marks "{…}", and what is read between them.
fn pieces(line: &str) -> Vec<(bool, &str)> {
    let (mut all, mut rest) = (Vec::new(), line);
    while !rest.is_empty() {
        // ("\{" is a bracket that is read.)
        let begin = rest
            .char_indices()
            .find(|(at, one)| *one == '{' && !rest[..*at].ends_with('\\'))
            .map(|(at, _)| at);
        match begin {
            Some(0) => {
                let end = rest.find('}').map_or(rest.len(), |at| at + 1);
                all.push((true, &rest[..end]));
                rest = &rest[end..];
            }
            at => {
                let end = at.unwrap_or(rest.len());
                all.push((false, &rest[..end]));
                rest = &rest[end..];
            }
        }
    }
    all
}

/// What counts in a mark: everything but places, which are decided here. The second one: it wants to be at the top.
fn without_places(mark: &str) -> (String, bool) {
    let mut above = false;
    let inside = mark.trim_start_matches('{').trim_end_matches('}');
    let kept: Vec<&str> = inside
        .split('\\')
        .skip(1)
        .filter(|one| {
            let number = one.trim_start_matches(|letter: char| !letter.is_ascii_digit());
            let name = &one[..one.len() - number.len()];
            above |= name == "an" && matches!(number.trim(), "7" | "8" | "9")
                || name == "a" && matches!(number.trim(), "5" | "6" | "7");
            !matches!(name, "an" | "a" | "q")
                && !["pos", "move", "org", "fad", "clip", "iclip"].iter().any(|other| one.starts_with(other))
        })
        .collect();
    (if kept.is_empty() { String::new() } else { format!("{{\\{}}}", kept.join("\\")) }, above)
}

fn letters(line: &str) -> usize {
    pieces(line).iter().filter(|(mark, _)| !mark).map(|(_, text)| text.chars().count()).sum()
}

/// Into so many lines of about the same length, between words.
fn broken(line: &str, count: usize) -> Vec<String> {
    let each = letters(line).div_ceil(count.max(1));
    let (mut all, mut now, mut long) = (Vec::new(), String::new(), 0);
    for (mark, piece) in pieces(line) {
        if mark {
            now += piece;
            continue;
        }
        for word in piece.split_inclusive(' ') {
            let own = word.trim_end().chars().count();
            // (The word goes to the side where more of it is.)
            if long > 0 && all.len() + 1 < count && long + own / 2 > each {
                all.push(std::mem::take(&mut now).trim_end().to_string());
                long = 0;
            }
            now += word;
            long += word.chars().count();
        }
    }
    all.push(now.trim_end().to_string());
    all
}

/// "&HBBGGRR&" out of "#rrggbb".
fn ink(color: &str) -> String {
    let [red, green, blue] = crate::skin::Rgb::typed(color).unwrap_or(crate::skin::Rgb([0; 3])).0;
    format!("&H{blue:02X}{green:02X}{red:02X}&")
}

/// How much is seen through: of 100 % nothing.
fn through(opacity: i32) -> String {
    format!("&H{:02X}&", 255 - opacity.clamp(0, 100) * 255 / 100)
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Where subtitles usually are.
    Below,
    Above,
    /// Right and upper edge.
    Corner(f64, f64),
}

/// One text, and the box behind it.
fn block(
    scene: &Scene,
    text: &str,
    place: Place,
    width: &mut dyn FnMut(&str) -> Option<f64>,
    all: &mut Vec<String>,
) {
    let look = &scene.look;
    let high = look.height();
    let yes = |on: bool| u8::from(on);
    let letter = format!(
        "\\fn{}\\fs{high:.1}\\b{}\\i{}\\blur0\\be0\\q2",
        look.font(),
        yes(look.bold),
        yes(look.italic)
    );
    let most = scene.wide * WHOLE * WIDEST;
    // The marks of a line count for the next ones, too; here each line stands for itself.
    let (mut above, mut marks, mut rows) = (place == Place::Above, String::new(), Vec::new());
    for line in text.split("\\N").flat_map(|line| line.split('\n')) {
        let clean: String = pieces(line)
            .into_iter()
            .map(|(mark, piece)| {
                if !mark {
                    return piece.to_string();
                }
                let (kept, top) = without_places(piece);
                above |= top;
                kept
            })
            .collect();
        let clean = clean.trim();
        let before = marks.clone();
        marks.extend(pieces(clean).iter().filter(|(mark, _)| *mark).map(|(_, mark)| *mark));
        if letters(clean) == 0 {
            continue;
        }
        let mut wide = |line: &str| {
            let measured = width(&format!("{{\\an7\\pos(0,0){letter}\\bord0\\shad0}}{line}"));
            measured.unwrap_or(letters(line) as f64 * high * 0.45)
        };
        let whole = format!("{before}{clean}");
        let long = wide(&whole);
        if long <= most || most <= 0.0 {
            rows.push((whole, long));
            continue;
        }
        let mut before = before;
        for part in broken(clean, (long / most).ceil() as usize) {
            let whole = format!("{before}{part}");
            before.extend(pieces(&part).iter().filter(|(mark, _)| *mark).map(|(_, mark)| *mark));
            let long = wide(&whole);
            rows.push((whole, long));
        }
    }
    if rows.is_empty() {
        return;
    }
    let step = high * f64::from(look.line_height.clamp(50, 250)) / 100.0;
    let tall = step * (rows.len() - 1) as f64 + high;
    let (top, bottom) = (
        scene.frame.top * WHOLE,
        (scene.frame.top + scene.frame.height() * f64::from(scene.place) / 100.0) * WHOLE,
    );
    let (beside, over) = if look.on_box { (high * 0.3, high * 0.1) } else { (0.0, 0.0) };
    let wide = rows.iter().map(|(_, wide)| *wide).fold(0.0, f64::max) + 2.0 * beside;
    let (middle, end) = match place {
        Place::Corner(right, top) => (right - wide / 2.0, top + over + tall),
        _ if above => (scene.middle * WHOLE, top + MARGIN + tall),
        _ => (scene.middle * WHOLE, (bottom - MARGIN).max(top + tall)),
    };
    if look.on_box {
        let shape = rounded(
            [middle - wide / 2.0, end - tall - over, wide, tall + 2.0 * over],
            f64::from(look.box_round.max(0)),
        );
        let (ink, through) = (ink(&look.box_color), through(look.box_opacity));
        all.push(format!("{{\\an7\\pos(0,0)\\bord0\\shad0\\blur0\\1c{ink}\\1a{through}\\p1}}{shape}"));
    }
    let shadow = if look.shadow {
        let (ink, through) = (ink(&look.shadow_color), through(look.shadow_opacity));
        format!("\\shad{:.1}\\4c{ink}\\4a{through}", f64::from(look.shadow_size.clamp(0, 100)) / 10.0)
    } else {
        "\\shad0".into()
    };
    let paint = format!(
        "\\bord{:.2}\\1c{}\\1a&H00&\\3c&H000000&\\3a&H00&{shadow}",
        f64::from(look.outline.clamp(0, 60)) / 10.0,
        ink(&look.color())
    );
    let count = rows.len();
    for (at, (line, _)) in rows.into_iter().enumerate() {
        let y = end - step * (count - 1 - at) as f64;
        all.push(format!("{{\\an2\\pos({middle:.1},{y:.1}){letter}{paint}}}{line}"));
    }
}

/// A rectangle with round corners, as a drawing of .ass.
fn rounded([left, top, wide, high]: [f64; 4], round: f64) -> String {
    let (right, bottom) = (left + wide, top + high);
    let r = round.min(high / 2.0).min(wide / 2.0);
    if r < 0.5 {
        return format!(
            "m {left:.1} {top:.1} l {right:.1} {top:.1} {right:.1} {bottom:.1} {left:.1} {bottom:.1}"
        );
    }
    // (So far from the corner the handles of a curve lie that looks like a quarter of a circle.)
    let h = r * 0.4477;
    format!(
        "m {:.1} {top:.1} l {:.1} {top:.1} b {:.1} {top:.1} {right:.1} {:.1} {right:.1} {:.1} l {right:.1} {:.1} b {right:.1} {:.1} {:.1} {bottom:.1} {:.1} {bottom:.1} \
         l {:.1} {bottom:.1} b {:.1} {bottom:.1} {left:.1} {:.1} {left:.1} {:.1} l {left:.1} {:.1} b {left:.1} {:.1} {:.1} {top:.1} {:.1} {top:.1}",
        left + r, right - r, right - h, top + h, top + r, bottom - r, bottom - h, right - h, right - r,
        left + r, left + h, bottom - h, bottom - r, top + r, top + h, left + h, left + r
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(look: SubtitleLook) -> Scene {
        let frame = Frame { top: 0.0, bottom: 1.0 };
        Scene {
            look,
            place: 100,
            frame,
            middle: 0.9,
            wide: 1.8,
            sample: None,
            clock: None,
            own: [true, true],
        }
    }

    fn drawn(scene: &Scene, text: &str) -> Vec<String> {
        // (Every letter is 20 wide.)
        let mut width = |line: &str| Some(letters(line) as f64 * 20.0);
        lines(scene, &[text.into(), String::new()], &mut width).split('\n').map(String::from).collect()
    }

    #[test]
    fn each_line_has_its_place() {
        let mut look = SubtitleLook { line_height: 150, ..SubtitleLook::default() };
        let all = drawn(&scene(look.clone()), "One\\NTwo");
        assert!(all[0].starts_with("{\\an2\\pos(648.0,629.0)") && all[0].ends_with("}One"), "{all:?}");
        assert!(all[1].starts_with("{\\an2\\pos(648.0,686.0)") && all.len() == 2, "{all:?}");
        // The box lies behind them, as wide as the longest one.
        look.on_box = true;
        let all = drawn(&scene(look), "One\\NThree");
        assert_eq!(all.len(), 3);
        assert!(all[0].contains("\\p1}m ") && all[0].contains("\\1a&H50&"), "{all:?}");
    }

    #[test]
    fn marks_count_for_the_next_line_and_places_do_not() {
        let all = drawn(&scene(SubtitleLook::default()), "{\\an8\\i1}One\\NTwo{\\i0}");
        assert!(all[0].ends_with("}{\\i1}One") && all[1].ends_with("}{\\i1}Two{\\i0}"), "{all:?}");
        // At the top, because the subtitles ask for it.
        assert!(all[0].starts_with("{\\an2\\pos(648.0,72.0)"), "{all:?}");
        assert_eq!(without_places("{\\pos(1,2)\\alpha&H80&\\a6}"), ("{\\alpha&H80&}".into(), true));
        assert_eq!(pieces("a\\{b{\\i1}c"), [(false, "a\\{b"), (true, "{\\i1}"), (false, "c")]);
    }

    #[test]
    fn a_long_line_is_broken_between_words() {
        let text = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen";
        let all = drawn(&scene(SubtitleLook::default()), text);
        assert_eq!(all.len(), 2, "{all:?}");
        let said: Vec<&str> = all.iter().map(|line| line.rsplit('}').next().unwrap()).collect();
        assert_eq!(said.join(" "), text);
        assert!(said.iter().all(|line| line.len() < 50), "{said:?}");
    }

    #[test]
    fn only_what_is_asked_for_is_drawn() {
        let mut one = scene(SubtitleLook::default());
        one.own = [false, false];
        assert_eq!(drawn(&one, "One"), [""]);
        one.sample = Some("Sample".into());
        assert!(drawn(&one, "One")[0].ends_with("}Sample"));
        // The time: its right edge is where it is told.
        one.clock = Some(("0:05".into(), 1000.0, 18.0));
        let all = drawn(&one, "");
        assert!(
            all.len() == 2 && all[0].starts_with("{\\an2\\pos(960.0,56.0)") && all[0].ends_with("}0:05"),
            "{all:?}"
        );
    }

    #[test]
    fn round_corners_never_overlap() {
        assert_eq!(rounded([0.0, 0.0, 10.0, 4.0], 0.0), "m 0.0 0.0 l 10.0 0.0 10.0 4.0 0.0 4.0");
        assert!(rounded([0.0, 0.0, 10.0, 4.0], 90.0).starts_with("m 2.0 0.0 l 8.0 0.0 b "));
    }

    #[test]
    fn it_waits_for_news() {
        let painter = Painter::default();
        let mut width = |_: &str, _: &Size| None;
        painter.show(scene(SubtitleLook::default()));
        painter.says(false, "One");
        assert!(painter.wait(&mut width).unwrap().0.ends_with("}One"));
        painter.says(false, "");
        assert_eq!(painter.wait(&mut width).unwrap().0, "");
        painter.end();
        assert_eq!(painter.wait(&mut width), None);
    }
}
