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
    /// From one line to the next, in percent of the usual.
    pub line_height: i32,
    pub shadow: bool,
    pub shadow_color: String,
    /// In percent.
    pub shadow_opacity: i32,
    /// How far from the letters, in tenths of what mpv calls 1.
    pub shadow_size: i32,
    /// A box behind the text.
    pub on_box: bool,
    pub box_color: String,
    pub box_opacity: i32,
    /// Its corners, as if the picture were 720 high.
    pub box_round: i32,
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
            line_height: 100,
            shadow: false,
            shadow_color: "#000000".into(),
            shadow_opacity: 80,
            shadow_size: 20,
            on_box: false,
            box_color: "#000000".into(),
            box_opacity: 69,
            box_round: 6,
        }
    }
}

/// How large mpv writes subtitles of 100 % in a window that is 720 high; its other texts would be smaller.
const LETTERS: f64 = 38.0;
/// The height that mpv measures its texts with.
pub const WHOLE: f64 = 720.0;
/// So far from the lower edge subtitles stay with the place 100 (`sub-margin-y` of mpv).
pub const MARGIN: f64 = 34.0;

/// Where subtitles may be, as parts of the height of what mpv draws on: 0 is its upper edge, 1 the lower one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub top: f64,
    pub bottom: f64,
}

impl Frame {
    pub fn height(self) -> f64 {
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
    /// "#rrggbb"
    pub fn color(&self) -> String {
        let own = Rgb::typed(&self.own_colour).filter(|_| self.colour == OWN).map(Rgb::text);
        own.unwrap_or_else(|| (*COLOURS.get(self.colour as usize).unwrap_or(&COLOURS[0])).to_string())
    }

    /// The other way: one of the list, if it is there.
    pub fn take_color(&mut self, color: &str) {
        let Some(color) = Rgb::typed(color) else { return };
        let listed = COLOURS.iter().position(|one| Rgb::typed(one) == Some(color));
        self.colour = listed.map_or(OWN, |at| at as i32);
        if listed.is_none() {
            self.own_colour = color.text();
        }
    }

    pub fn font(&self) -> &str {
        if self.font.trim().is_empty() {
            crate::fonts::for_mpv()
        } else {
            self.font.trim()
        }
    }

    fn scale(&self) -> f64 {
        f64::from(self.size.clamp(30, 300)) / 100.0
    }

    /// Of one line, in a picture that is 720 high.
    pub fn height(&self) -> f64 {
        LETTERS * self.scale()
    }

    /// What mpv adds between two lines (`sub-line-spacing`), in real pixels. `whole`: the height of what it draws on.
    pub fn spacing(&self, whole: f64) -> f64 {
        self.height() * f64::from(self.line_height.clamp(50, 250) - 100) / 100.0 * whole / WHOLE
    }

    /// What mpv shows at the upper right: where one is in the film, in the same look. (The owner, 2026-12-31: as in VLC.)
    pub fn options_for_place(&self) -> Vec<(&'static str, String)> {
        let (back, size) = if self.shadow {
            let size = f64::from(self.shadow_size.clamp(0, 100)) / 10.0;
            (with_alpha(&self.shadow_color, self.shadow_opacity), size)
        } else {
            (NOTHING.into(), 0.0)
        };
        let [font, scale, bold, italic, outline] = self.letters();
        vec![
            ("osd-font", font),
            ("osd-scale", scale),
            ("osd-bold", bold),
            ("osd-italic", italic),
            ("osd-border-size", outline),
            ("osd-color", self.color()),
            ("osd-back-color", back),
            // (Never a box: everything that this program draws would get one, too. With a box src/painter.rs writes the time.)
            ("osd-border-style", "outline-and-shadow".into()),
            ("osd-shadow-offset", format!("{size:.1}")),
            ("osd-font-size", format!("{LETTERS:.0}")),
            ("osd-align-x", "right".into()),
            ("osd-align-y", "top".into()),
        ]
    }

    fn letters(&self) -> [String; 5] {
        let yes = |on: bool| String::from(if on { "yes" } else { "no" });
        let outline = format!("{:.1}", f64::from(self.outline.clamp(0, 60)) / 10.0);
        [self.font().into(), format!("{:.2}", self.scale()), yes(self.bold), yes(self.italic), outline]
    }

    /// For mpv. On a box src/painter.rs draws them, and those of mpv cannot be seen.
    pub fn options(&self) -> Vec<(&'static str, String)> {
        let [font, scale, bold, italic, outline] = self.letters();
        let shadow = self.shadow && !self.on_box;
        vec![
            ("sub-scale", scale),
            ("sub-pos", self.place.clamp(0, 100).to_string()),
            ("sub-font", font),
            ("sub-color", if self.on_box { NOTHING.into() } else { self.color() }),
            ("sub-border-color", if self.on_box { NOTHING } else { "#000000" }.into()),
            ("sub-bold", bold),
            ("sub-italic", italic),
            ("sub-border-size", outline),
            ("sub-border-style", "outline-and-shadow".into()),
            (
                "sub-back-color",
                if shadow { with_alpha(&self.shadow_color, self.shadow_opacity) } else { NOTHING.into() },
            ),
            (
                "sub-shadow-offset",
                if shadow {
                    format!("{:.1}", f64::from(self.shadow_size.clamp(0, 100)) / 10.0)
                } else {
                    "0".into()
                },
            ),
        ]
    }
}

/// A color that is not seen.
const NOTHING: &str = "#00000000";

/// "#aarrggbb", as mpv wants it.
fn with_alpha(color: &str, opacity: i32) -> String {
    let color = Rgb::typed(color).unwrap_or(Rgb([0; 3])).text();
    format!("#{:02X}{}", opacity.clamp(0, 100) * 255 / 100, color.trim_start_matches('#').to_uppercase())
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

    fn find(options: &[(&'static str, String)], name: &str) -> String {
        options.iter().find(|(other, _)| *other == name).unwrap().1.clone()
    }

    #[test]
    fn look_as_options() {
        let mut look = SubtitleLook::default();
        let all = look.options();
        assert_eq!((find(&all, "sub-scale"), find(&all, "sub-font")), ("1.00".into(), "sans-serif".into()));
        assert_eq!(
            (find(&all, "sub-color"), find(&all, "sub-shadow-offset")),
            ("#FFFFFF".into(), "0".into())
        );
        (look.size, look.colour, look.font, look.shadow) = (150, 99, " Noto Serif ".into(), true);
        (look.shadow_color, look.shadow_opacity) = ("#ff0000".into(), 50);
        let all = look.options();
        assert_eq!((find(&all, "sub-scale"), find(&all, "sub-font")), ("1.50".into(), "Noto Serif".into()));
        assert_eq!(
            (find(&all, "sub-back-color"), find(&all, "sub-shadow-offset")),
            ("#7FFF0000".into(), "2.0".into())
        );
        // On a box they are drawn by this program: nothing of those of mpv is seen.
        look.on_box = true;
        let all = look.options();
        for name in ["sub-color", "sub-border-color", "sub-back-color"] {
            assert_eq!(find(&all, name), NOTHING);
        }
    }

    #[test]
    fn the_place_is_written_as_the_subtitles() {
        let mut look =
            SubtitleLook { size: 150, font: "Noto Serif".into(), place: 20, ..SubtitleLook::default() };
        let all = look.options_for_place();
        assert_eq!((find(&all, "osd-scale"), find(&all, "osd-font")), ("1.50".into(), "Noto Serif".into()));
        assert!(all.iter().all(|(name, _)| name.starts_with("osd-") && *name != "osd-pos"));
        (look.on_box, look.shadow, look.shadow_opacity) = (true, true, 100);
        let all = look.options_for_place();
        assert_eq!(find(&all, "osd-border-style"), "outline-and-shadow");
        assert_eq!(
            (find(&all, "osd-back-color"), find(&all, "osd-color")),
            ("#FF000000".into(), "#FFFFFF".into())
        );
    }

    #[test]
    fn the_height_of_a_line() {
        let mut look = SubtitleLook::default();
        assert_eq!(look.spacing(1440.0), 0.0);
        look.line_height = 150;
        assert_eq!((look.spacing(720.0), look.spacing(1440.0)), (19.0, 38.0));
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
    fn a_color_of_ones_own() {
        let mut look = SubtitleLook { own_colour: "#ff8800".into(), ..SubtitleLook::default() };
        assert_eq!(look.color(), "#FFFFFF");
        look.colour = OWN;
        assert_eq!(look.color(), "#ff8800");
        look.own_colour = "orange?".into();
        assert_eq!(look.color(), "#FFFFFF");
        look.take_color("#123456");
        assert_eq!((look.colour, look.color()), (OWN, "#123456".into()));
        // One of the list is that one.
        look.take_color("#ffe600");
        assert_eq!((look.colour, look.own_colour.as_str()), (1, "#123456"));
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
