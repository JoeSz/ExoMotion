//! The bar in the window of mpv for HDR (src/hdr.rs): our own window is not seen there, so mpv draws the buttons, as an ASS subtitle.
//! They are the same ones as below the picture (src/toolbar.rs).
use crate::shapes::drawing;
use crate::toolbar::{fitting, GAP, LINE};

/// Everything is measured as if the window were so high.
pub const HEIGHT: f64 = 1080.0;
/// So many times larger than in our window.
const LARGER: f64 = 1.5;
const EDGE: f64 = 24.0;
/// Here it begins.
pub const TOP: f64 = HEIGHT - 150.0;
const ACCENT: &str = "E9AE3D";

/// What is seen now.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// With `HEIGHT` as the height.
    pub width: f64,
    pub buttons: Vec<String>,
    pub playing: bool,
    pub muted: bool,
    pub volume: f64,
    pub loudest: f64,
    /// 0 to 1; `None`: the length is not known.
    pub position: Option<f64>,
    pub times: String,
    /// Buttons that are switched on.
    pub lit: Vec<String>,
    pub bar: bool,
    pub note: String,
    pub mouse: (f64, f64),
}

/// What lies under the mouse.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Button(String),
    /// 0 to 1.
    Position(f64),
    Volume(f64),
    Bar,
    Nothing,
}

fn icon(id: &str, view: &View) -> &'static str {
    macro_rules! svg {
        ($name:literal) => {
            include_str!(concat!("../ui/icons/", $name, ".svg"))
        };
    }
    match id {
        "open" => svg!("open"),
        "address" => svg!("address"),
        "back" => svg!("back"),
        "play" if view.playing => svg!("pause"),
        "play" => svg!("play"),
        "forward" => svg!("forward"),
        "stop" => svg!("stop"),
        "previous" => svg!("previous"),
        "next" => svg!("next"),
        "slower" => svg!("slower"),
        "faster" => svg!("faster"),
        "shuffle" => svg!("shuffle"),
        "repeat" => svg!("repeat"),
        "volume" if view.muted => svg!("muted"),
        "volume" => svg!("volume"),
        "sound" => svg!("equalizer"),
        "next-audio" => svg!("music"),
        "next-subtitle" => svg!("subtitle"),
        "find-subtitles" => svg!("find"),
        "picture" => svg!("look"),
        "save-picture" => svg!("camera"),
        "cut" => svg!("cut"),
        "convert" => svg!("convert"),
        "record" => svg!("record"),
        "cast" => svg!("cast"),
        "list" => svg!("list"),
        "only-video" => svg!("only-video"),
        // (It is only seen in full screen.)
        "full" => svg!("leave-full"),
        _ => svg!("settings"),
    }
}

/// Where the parts are: left, top, width, height.
struct Places {
    frame: [f64; 4],
    slider: [f64; 4],
    buttons: Vec<(String, f64, f64)>,
}

const BUTTON: f64 = 40.0 * LARGER;
const VOLUME_SLIDER: f64 = 120.0 * LARGER;

fn places(view: &View) -> Places {
    let width = (view.width - 2.0 * EDGE).min(1400.0);
    let (left, top) = ((view.width - width) / 2.0, TOP);
    let room = width - 2.0 * EDGE;
    let list = fitting(&view.buttons, (room / LARGER) as f32);
    let size = |id: &str| match id {
        GAP => 0.0,
        LINE => 13.0 * LARGER,
        "volume" => BUTTON + VOLUME_SLIDER + 50.0 * LARGER,
        _ => BUTTON,
    };
    let used: f64 = list.iter().map(|id| size(id)).sum();
    let mut x = left + EDGE;
    let mut buttons = Vec::new();
    for id in list {
        let own = if id == GAP { (room - used).max(0.0) } else { size(&id) };
        buttons.push((id, x, own));
        x += own;
    }
    // (As wide as it can become: the slider beside it does not move.)
    let long = view.times.split_once(" / ").map_or(0, |(_, whole)| 2 * whole.chars().count() + 3);
    let times = view.times.chars().count().max(long) as f64 * 13.5 + 20.0;
    Places {
        frame: [left, top, width, 126.0],
        slider: [left + EDGE, top + 14.0, room - times, 36.0],
        buttons,
    }
}

fn contains([left, top, width, height]: [f64; 4], (x, y): (f64, f64)) -> bool {
    x >= left && x <= left + width && y >= top && y <= top + height
}

/// What is at this place, when the bar is seen.
pub fn hit(view: &View, mouse: (f64, f64)) -> Hit {
    let places = places(view);
    if !view.bar || !contains(places.frame, mouse) {
        return Hit::Nothing;
    }
    let part = |left: f64, width: f64| ((mouse.0 - left) / width).clamp(0.0, 1.0);
    if contains(places.slider, mouse) && view.position.is_some() {
        return Hit::Position(part(places.slider[0], places.slider[2]));
    }
    let top = places.frame[1] + 56.0;
    for (id, x, width) in &places.buttons {
        if id == GAP || id == LINE || !contains([*x, top, *width, BUTTON], mouse) {
            continue;
        }
        if id == "volume" && mouse.0 > x + BUTTON {
            if mouse.0 > x + BUTTON + VOLUME_SLIDER + 8.0 {
                return Hit::Bar;
            }
            return Hit::Volume(part(x + BUTTON, VOLUME_SLIDER) * view.loudest);
        }
        return Hit::Button(id.clone());
    }
    Hit::Bar
}

/// While the slider is held the mouse may leave it: where it would be.
pub fn slider_at(view: &View, x: f64, volume: bool) -> f64 {
    let places = places(view);
    let (left, width) = if volume {
        let own = places.buttons.iter().find(|(id, ..)| id == "volume").map_or(0.0, |(_, x, _)| x + BUTTON);
        (own, VOLUME_SLIDER)
    } else {
        (places.slider[0], places.slider[2])
    };
    ((x - left) / width).clamp(0.0, 1.0) * if volume { view.loudest } else { 1.0 }
}

fn rectangle([left, top, width, height]: [f64; 4]) -> String {
    let (right, bottom) = (left + width, top + height);
    format!("m {left:.1} {top:.1} l {right:.1} {top:.1} {right:.1} {bottom:.1} {left:.1} {bottom:.1}")
}

fn round(x: f64, y: f64, size: f64) -> String {
    let points = (0..20).map(|step| {
        let angle = f64::from(step) * std::f64::consts::TAU / 20.0;
        format!(
            "{} {:.1} {:.1}",
            if step == 0 {
                "m"
            } else if step == 1 {
                "l"
            } else {
                ""
            },
            x + size * angle.cos(),
            y + size * angle.sin()
        )
    });
    points.collect::<Vec<_>>().join(" ")
}

/// Nothing in it may be read as an order.
fn plain(text: &str) -> String {
    text.replace('\\', "\\\u{2060}").replace('{', "\\{").replace('}', "\\}").replace(['\r', '\n'], "\\N")
}

/// The lines for `osd-overlay`; empty: nothing is seen.
pub fn lines(view: &View) -> String {
    let mut lines = Vec::new();
    // Colours are blue, green, red there; the second one is how much is seen through.
    let mut shape = |colour: &str, through: &str, what: String| {
        lines.push(format!("{{\\an7\\pos(0,0)\\bord0\\shad0\\1c&H{colour}&\\1a&H{through}&\\p1}}{what}"));
    };
    let mut texts = Vec::new();
    if view.bar {
        let places = places(view);
        shape("201C1B", "30", rectangle(places.frame));
        let slider =
            |[left, top, width, height]: [f64; 4], part: f64, shape: &mut dyn FnMut(&str, &str, String)| {
                let middle = top + height / 2.0;
                shape("808080", "60", rectangle([left, middle - 3.0, width, 6.0]));
                shape(ACCENT, "00", rectangle([left, middle - 3.0, width * part, 6.0]));
                shape("F0F0F0", "00", round(left + width * part, middle, 10.0));
            };
        if let Some(position) = view.position {
            slider(places.slider, position.clamp(0.0, 1.0), &mut shape);
        }
        let [left, top, width, _] = places.frame;
        texts.push((6, left + width - EDGE, top + 32.0, 26.0, plain(&view.times)));
        let line = top + 56.0;
        let under = hit(view, view.mouse);
        for (id, x, own) in &places.buttons {
            match id.as_str() {
                GAP => continue,
                LINE => {
                    shape("FFFFFF", "A0", rectangle([x + own / 2.0, line + 16.0, 1.5, BUTTON - 32.0]));
                    continue;
                }
                _ => {}
            }
            if under == Hit::Button(id.clone()) {
                shape("FFFFFF", "D8", rectangle([*x, line + 2.0, BUTTON, BUTTON - 4.0]));
            }
            let colour = if view.lit.contains(id) { ACCENT } else { "F0F0F0" };
            shape(colour, "00", drawing(icon(id, view), (x + 11.0, line + 11.0), BUTTON - 22.0));
            if id == "volume" {
                let part = (view.volume / view.loudest).clamp(0.0, 1.0);
                slider([x + BUTTON, line, VOLUME_SLIDER, BUTTON], part, &mut shape);
                let text = if view.muted { "–".into() } else { format!("{:.0} %", view.volume) };
                texts.push((6, x + own - 2.0, line + BUTTON / 2.0, 24.0, text));
            }
        }
    }
    if !view.note.is_empty() {
        let text = plain(&view.note);
        lines.push(format!("{{\\an7\\pos(40,36)\\fs34\\bord3\\shad0\\1c&HFFFFFF&\\3c&H202020&}}{text}"));
    }
    for (anchor, x, y, size, text) in texts {
        lines
            .push(format!("{{\\an{anchor}\\pos({x:.1},{y:.1})\\fs{size}\\bord0\\shad0\\1c&HF0F0F0&}}{text}"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View {
            width: 1920.0,
            buttons: ["play", "stop", "-", GAP, "volume", "full"].map(String::from).into(),
            loudest: 200.0,
            volume: 100.0,
            position: Some(0.5),
            times: "0:10 / 0:20".into(),
            bar: true,
            ..View::default()
        }
    }

    #[test]
    fn what_is_under_the_mouse() {
        let view = view();
        let line = HEIGHT - 150.0 + 56.0 + 30.0;
        // The bar is 1400 wide and in the middle: from 260 to 1660.
        assert_eq!(hit(&view, (300.0, line)), Hit::Button("play".into()));
        assert_eq!(hit(&view, (360.0, line)), Hit::Button("stop".into()));
        assert_eq!(hit(&view, (800.0, line)), Hit::Bar);
        assert_eq!(hit(&view, (1630.0, line)), Hit::Button("full".into()));
        assert_eq!(hit(&view, (800.0, 200.0)), Hit::Nothing);
        assert_eq!(hit(&View { bar: false, ..view.clone() }, (300.0, line)), Hit::Nothing);
        let Hit::Position(part) = hit(&view, (800.0, 962.0)) else { panic!("no slider") };
        assert!((0.4..0.5).contains(&part), "{part}");
        assert_eq!(slider_at(&view, 0.0, false), 0.0);
        assert_eq!(slider_at(&view, 9999.0, true), 200.0);
        assert!(matches!(hit(&view, (1450.0, line)), Hit::Volume(_)));
    }

    #[test]
    fn what_is_drawn() {
        let text = lines(&view());
        assert!(text.contains("0:10 / 0:20") && text.contains("100 %"), "{text}");
        assert_eq!(lines(&View { bar: false, ..view() }), "");
        let note = lines(&View { bar: false, note: "a{\\b1}\nb".into(), ..view() });
        assert!(note.ends_with("a\\{\\\u{2060}b1\\}\\Nb"), "{note}");
    }
}
