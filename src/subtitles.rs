//! How subtitles look. (Those with a look of their own, .ass, keep it; only size and place count for them.)
use crate::skin::Rgb;
use serde::{Deserialize, Serialize};

/// In the order of ui/panels.slint.
const COLOURS: [&str; 4] = ["#FFFFFF", "#FFE600", "#C8C8C8", "#7CFC7C"];
/// After them: a colour of the user.
pub const OWN: i32 = COLOURS.len() as i32;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct SubtitleLook {
    /// In percent.
    pub size: i32,
    /// 100: at the bottom, 0: at the top.
    pub place: i32,
    /// Empty: the usual one.
    pub font: String,
    pub colour: i32,
    /// "#rrggbb"; counts when `colour` is `OWN`.
    pub own_colour: String,
    pub bold: bool,
    pub italic: bool,
    /// In tenths of what mpv calls 1.
    pub outline: i32,
    /// A dark box behind the text.
    pub on_box: bool,
}

impl Default for SubtitleLook {
    fn default() -> SubtitleLook {
        SubtitleLook {
            size: 100,
            place: 100,
            font: String::new(),
            colour: 0,
            own_colour: COLOURS[0].into(),
            bold: false,
            italic: false,
            outline: 17,
            on_box: false,
        }
    }
}

/// How large mpv writes subtitles of 100 % in a window that is 720 high; its other texts would be smaller.
const HEIGHT: &str = "38";
/// The height that mpv measures its texts with.
const WHOLE: f64 = 720.0;
/// The height that it measures places in them with (`\pos`).
const PLACES: f64 = 288.0;
/// So far from the lower edge subtitles stay with the place 100 (`sub-margin-y` of mpv).
const MARGIN: f64 = 34.0;

/// Where subtitles may be, as parts of the height of what mpv draws on: 0 is its upper edge, 1 the lower one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub top: f64,
    pub bottom: f64,
}

impl Frame {
    fn height(self) -> f64 {
        (self.bottom - self.top).max(0.01)
    }

    /// For `sub-pos`: where the user wants them, but higher when something lies over the picture from `free` on downwards.
    /// (The owner, 2027-01-01: the controls in full screen hid them.)
    pub fn place(self, wanted: i32, free: Option<f64>) -> i32 {
        let wanted = wanted.clamp(0, 100);
        let Some(free) = free else { return wanted };
        let most = (free + MARGIN / WHOLE - self.top) / self.height() * 100.0;
        wanted.min(most.floor().max(0.0) as i32)
    }
}

impl SubtitleLook {
    /// The same look for what is written at the upper right: where one is in the film. (The owner, 2026-12-31: as in VLC.)
    pub fn options_for_place(&self) -> Vec<(String, String)> {
        let same = self.options().into_iter().filter(|(name, _)| *name != "sub-pos");
        let mut all: Vec<_> = same.map(|(name, value)| (name.replacen("sub-", "osd-", 1), value)).collect();
        let own = [("osd-font-size", HEIGHT), ("osd-align-x", "right"), ("osd-align-y", "top")];
        all.extend(own.map(|(name, value)| (name.to_string(), value.to_string())));
        all
    }

    /// A text for `show-text` of mpv that looks like subtitles and lies where they would, for a moment without any. `place`: as
    /// `sub-pos`, `middle`: of the picture, in parts of the height.
    pub fn sample(&self, text: &str, place: i32, frame: Frame, middle: f64) -> String {
        let high = text.lines().count() as f64 * 38.0 * f64::from(self.size.clamp(30, 300)) / 100.0;
        let bottom = (frame.top + frame.height() * f64::from(place) / 100.0) * WHOLE - MARGIN;
        let bottom = bottom.max(frame.top * WHOLE + high);
        let text = text.replace('\n', "\\N");
        let (x, y) = (middle * PLACES, bottom / WHOLE * PLACES);
        format!("${{osd-ass-cc/0}}{{\\an2\\pos({x:.1},{y:.1})}}{text}")
    }

    pub fn options(&self) -> [(&'static str, String); 9] {
        let own = Rgb::typed(&self.own_colour).filter(|_| self.colour == OWN).map(|own| own.text());
        let colour =
            own.unwrap_or_else(|| (*COLOURS.get(self.colour as usize).unwrap_or(&COLOURS[0])).to_string());
        let yes = |on: bool| String::from(if on { "yes" } else { "no" });
        let font = if self.font.trim().is_empty() { "sans-serif" } else { self.font.trim() };
        [
            ("sub-scale", format!("{:.2}", f64::from(self.size.clamp(30, 300)) / 100.0)),
            ("sub-pos", self.place.clamp(0, 100).to_string()),
            ("sub-font", font.into()),
            ("sub-color", colour),
            ("sub-bold", yes(self.bold)),
            ("sub-italic", yes(self.italic)),
            ("sub-border-size", format!("{:.1}", f64::from(self.outline.clamp(0, 60)) / 10.0)),
            ("sub-back-color", if self.on_box { "#B0000000" } else { "#00000000" }.into()),
            ("sub-border-style", if self.on_box { "background-box" } else { "outline-and-shadow" }.into()),
        ]
    }
}

/// Two key presses put subtitles in time: one when a sentence is heard, one when it is read. Gives by how much later they have
/// to come, in seconds; what is more than a minute apart does not belong together.
#[derive(Default)]
pub struct InTime {
    heard: Option<f64>,
    seen: Option<f64>,
}

impl InTime {
    pub fn mark(&mut self, heard: bool, position: f64) -> Option<f64> {
        *if heard { &mut self.heard } else { &mut self.seen } = Some(position);
        let later = self.heard? - self.seen?;
        // The other one may be from long ago: then this one is the first of two.
        *self = InTime::default();
        if later.abs() <= 60.0 {
            return Some(later);
        }
        *if heard { &mut self.heard } else { &mut self.seen } = Some(position);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_as_options() {
        let find = |look: &SubtitleLook, name: &str| {
            look.options().into_iter().find(|(other, _)| *other == name).unwrap().1
        };
        let mut look = SubtitleLook::default();
        assert_eq!((find(&look, "sub-scale"), find(&look, "sub-font")), ("1.00".into(), "sans-serif".into()));
        (look.size, look.colour, look.font, look.on_box) = (150, 99, " Noto Serif ".into(), true);
        assert_eq!((find(&look, "sub-scale"), find(&look, "sub-font")), ("1.50".into(), "Noto Serif".into()));
        assert_eq!(
            (find(&look, "sub-color"), find(&look, "sub-border-style")),
            ("#FFFFFF".into(), "background-box".into())
        );
    }

    #[test]
    fn the_place_is_written_as_the_subtitles() {
        let look =
            SubtitleLook { size: 150, font: "Noto Serif".into(), place: 20, ..SubtitleLook::default() };
        let all = look.options_for_place();
        let find = |name: &str| all.iter().find(|(other, _)| other == name).map(|(_, value)| value.as_str());
        assert_eq!((find("osd-scale"), find("osd-font")), (Some("1.50"), Some("Noto Serif")));
        assert_eq!((find("osd-align-x"), find("osd-pos"), find("sub-font")), (Some("right"), None, None));
    }

    #[test]
    fn they_stay_above_what_lies_over_the_picture() {
        let all = Frame { top: 0.0, bottom: 1.0 };
        assert_eq!((all.place(100, None), all.place(130, None)), (100, 100));
        // The controls begin at 80 % of the height: the last line ends there.
        let raised = all.place(100, Some(0.8));
        assert_eq!(raised, 84);
        assert!(f64::from(raised) / 100.0 - MARGIN / WHOLE <= 0.8);
        // Who wants them higher up has them there.
        assert_eq!(all.place(40, Some(0.8)), 40);
        // Only in the film, which has black above and below it.
        let film = Frame { top: 0.1, bottom: 0.9 };
        assert_eq!((film.place(100, Some(0.95)), film.place(100, Some(0.7))), (100, 80));
        assert_eq!(Frame { top: 0.0, bottom: 0.0 }.place(100, Some(-1.0)), 0);
    }

    #[test]
    fn a_sample_lies_where_subtitles_would() {
        let (look, all) = (SubtitleLook::default(), Frame { top: 0.0, bottom: 1.0 });
        let sample = look.sample("One\nTwo", 100, all, 0.9);
        assert_eq!(sample, "${osd-ass-cc/0}{\\an2\\pos(259.2,274.4)}One\\NTwo");
        // At the top it is not cut off.
        assert!(look.sample("One\nTwo", 0, all, 0.9).contains("pos(259.2,30.4)"));
    }

    #[test]
    fn a_colour_of_ones_own() {
        let colour = |look: &SubtitleLook| {
            look.options().into_iter().find(|(name, _)| *name == "sub-color").unwrap().1
        };
        let mut look = SubtitleLook { own_colour: "#ff8800".into(), ..SubtitleLook::default() };
        assert_eq!(colour(&look), "#FFFFFF");
        look.colour = OWN;
        assert_eq!(colour(&look).to_lowercase(), "#ff8800");
        look.own_colour = "orange?".into();
        assert_eq!(colour(&look), "#FFFFFF");
    }

    #[test]
    fn two_presses_put_them_in_time() {
        let mut marks = InTime::default();
        assert_eq!(marks.mark(true, 10.0), None);
        // Read two seconds after it was heard: they have to come earlier.
        assert_eq!(marks.mark(false, 12.0), Some(-2.0));
        assert_eq!(marks.mark(false, 20.0), None);
        assert_eq!(marks.mark(true, 21.5), Some(1.5));
        assert_eq!(marks.mark(true, 30.0), None);
        // Much later: a new beginning.
        assert_eq!(marks.mark(false, 200.0), None);
        assert_eq!(marks.mark(true, 201.0), Some(1.0));
    }
}
