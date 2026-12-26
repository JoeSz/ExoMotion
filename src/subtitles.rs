//! How subtitles look. (Those with a look of their own, .ass, keep it; only size and place count for them.)
use serde::{Deserialize, Serialize};

/// In the order of ui/panels.slint.
const COLOURS: [&str; 4] = ["#FFFFFF", "#FFE600", "#C8C8C8", "#7CFC7C"];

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
    /// In tenths of what mpv calls 1.
    pub outline: i32,
    /// A dark box behind the text.
    pub on_box: bool,
}

impl Default for SubtitleLook {
    fn default() -> SubtitleLook {
        SubtitleLook { size: 100, place: 100, font: String::new(), colour: 0, outline: 17, on_box: false }
    }
}

impl SubtitleLook {
    pub fn options(&self) -> [(&'static str, String); 7] {
        let colour = COLOURS.get(self.colour as usize).unwrap_or(&COLOURS[0]);
        let font = if self.font.trim().is_empty() { "sans-serif" } else { self.font.trim() };
        [
            ("sub-scale", format!("{:.2}", f64::from(self.size.clamp(30, 300)) / 100.0)),
            ("sub-pos", self.place.clamp(0, 100).to_string()),
            ("sub-font", font.into()),
            ("sub-color", (*colour).into()),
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
