//! How the picture is shown: its place in the window, colours, turning. Nothing here knows of mpv but the names of its options.
use crate::improve::{self, Improve};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    /// The whole video is seen. (Always the first one: nothing is cut off without being asked. The owner, 2026-12-26.)
    #[default]
    Whole,
    /// No black: what does not fit is cut off ("cover" in CSS).
    Fill,
    Width,
    Height,
    /// One pixel of the video is one of the screen.
    Original,
}

pub const FITS: [Fit; 5] = [Fit::Whole, Fit::Fill, Fit::Width, Fit::Height, Fit::Original];

/// Width through height, as in VLC: what the picture is stretched to, or cut to. The first one: as it is. (In the order of `Words.ratio` in ui/words.slint.)
pub const RATIOS: [&str; 10] =
    ["", "16:9", "4:3", "16:10", "1.85:1", "2.21:1", "2.35:1", "2.39:1", "5:4", "1:1"];

fn ratio(text: &str) -> Option<f64> {
    let (wide, high) = text.split_once(':')?;
    let ratio = wide.parse::<f64>().ok()? / high.parse::<f64>().ok()?;
    (ratio.is_finite() && ratio > 0.0).then_some(ratio)
}

/// Films with a picture for each eye, for red-cyan glasses.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Eyes {
    #[default]
    Off,
    /// Side by side, each of them half as wide as it is meant to be.
    Beside,
    /// One above the other.
    Above,
}

pub const EYES: [Eyes; 3] = [Eyes::Off, Eyes::Beside, Eyes::Above];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Look {
    pub fit: Fit,
    pub zoom: f64,
    /// Moved by so many widths and heights of the video.
    pub pan: (f64, f64),
    /// Clockwise: 0, 90, 180 or 270.
    pub turn: u32,
    pub mirror: bool,
    pub flip: bool,
    /// -100 to 100, like the next four.
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub gamma: i32,
    pub hue: i32,
    /// 0 to 100.
    pub sharpness: i32,
    /// Against noise, 0 to 100 (src/noise.rs).
    pub noise: i32,
    /// Light, haze, contrast and color by themselves (src/improve.rs), and how strong, 0 to 100.
    pub improve: Improve,
    pub improve_strength: i32,
    pub smooth_bands: bool,
    /// Against the combs of old television recordings; only where the video says that it needs it.
    pub deinterlace: bool,
    /// Also where the video does not say it: many old files have forgotten it.
    pub deinterlace_always: bool,
    pub eyes: Eyes,
    pub swap_eyes: bool,
    /// Without its black bars: "1920x800+0+140".
    pub crop: String,
    /// It was cut to one of `RATIOS`, not where the black bars were found.
    pub crop_to: String,
    /// One of `RATIOS`: the video itself says something wrong.
    pub aspect: String,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            fit: Fit::Whole,
            zoom: 1.0,
            pan: (0.0, 0.0),
            turn: 0,
            mirror: false,
            flip: false,
            brightness: 0,
            contrast: 0,
            saturation: 0,
            gamma: 0,
            hue: 0,
            sharpness: 0,
            noise: 0,
            improve: Improve::Off,
            improve_strength: 80,
            smooth_bands: false,
            deinterlace: true,
            deinterlace_always: false,
            eyes: Eyes::Off,
            swap_eyes: false,
            crop: String::new(),
            crop_to: String::new(),
            aspect: String::new(),
        }
    }
}

impl Look {
    /// What makes sense for every video: not the turning, cutting and moving of this one.
    pub fn for_all(&self) -> Look {
        Look {
            zoom: 1.0,
            pan: (0.0, 0.0),
            turn: 0,
            mirror: false,
            flip: false,
            eyes: Eyes::Off,
            swap_eyes: false,
            crop: String::new(),
            crop_to: String::new(),
            aspect: String::new(),
            ..self.clone()
        }
    }

    /// Against combs. 0: where the video says so, 1: always, 2: never.
    pub fn combs(&self) -> usize {
        match (self.deinterlace, self.deinterlace_always) {
            (true, false) => 0,
            (true, true) => 1,
            (false, _) => 2,
        }
    }

    pub fn set_combs(&mut self, how: usize) {
        (self.deinterlace, self.deinterlace_always) = (how != 2, how == 1);
    }

    /// Cuts the middle of the picture out: `to` is one of `RATIOS`, `size` that of the video in pixels, `shown` its width through its height as it is seen now.
    pub fn cut_to(&mut self, to: &str, size: (f64, f64), shown: f64) {
        let (width, height) = size;
        let of_crop = |crop: &str| {
            let (wide, high) = crop.split('+').next()?.split_once('x')?;
            Some(wide.parse::<f64>().ok()? / high.parse::<f64>().ok()?)
        };
        // How wide one pixel is seen. (What is seen now may be cut already.)
        let pixel = match ratio(&self.aspect) {
            Some(aspect) => aspect * height / width,
            None => shown / of_crop(&self.crop).unwrap_or(width / height),
        };
        (self.crop, self.crop_to) = (String::new(), String::new());
        let Some(wanted) =
            ratio(to).filter(|_| width > 0.0 && height > 0.0 && pixel.is_finite() && pixel > 0.0)
        else {
            return;
        };
        let wanted = if self.turn % 180 == 90 { 1.0 / wanted } else { wanted } / pixel;
        // (Even numbers: the colours of two pixels lie together.)
        let even = |number: f64| ((number / 2.0).round() * 2.0).max(2.0);
        let (w, h) = if wanted > width / height {
            (width, even(width / wanted))
        } else {
            (even(height * wanted), height)
        };
        let (w, h) = (w.min(width), h.min(height));
        self.crop_to = to.into();
        self.crop = format!("{w}x{h}+{}+{}", ((width - w) / 2.0).floor(), ((height - h) / 2.0).floor());
    }

    pub fn change_zoom(&mut self, larger: bool) {
        let zoom = self.zoom * if larger { 1.1 } else { 1.0 / 1.1 };
        // (Back at the whole picture it lies in the middle again.)
        self.zoom = if (zoom - 1.0).abs() < 0.04 { 1.0 } else { zoom.clamp(0.25, 16.0) };
        if self.zoom <= 1.0 {
            self.pan = (0.0, 0.0);
        }
    }

    pub fn turn_by(&mut self, degrees: i32) {
        self.turn = (self.turn as i32 + degrees).rem_euclid(360) as u32;
    }

    /// Something is done to every picture by the processor.
    pub fn needs_filters(&self) -> bool {
        self.mirror || self.flip || self.eyes != Eyes::Off
    }

    fn filters(&self) -> String {
        let mut filters = Vec::new();
        if let Some(from) = match (self.eyes, self.swap_eyes) {
            (Eyes::Off, _) => None,
            (Eyes::Beside, false) => Some("sbs2l"),
            (Eyes::Beside, true) => Some("sbs2r"),
            (Eyes::Above, false) => Some("ab2l"),
            (Eyes::Above, true) => Some("ab2r"),
        } {
            // Red for the left eye, cyan for the right one, with the colours of Dubois.
            filters.push(format!("@exo-eyes:stereo3d={from}:arcd"));
        }
        if self.mirror {
            filters.push("@exo-mirror:hflip".into());
        }
        if self.flip {
            filters.push("@exo-flip:vflip".into());
        }
        filters.join(",")
    }

    /// The options of mpv. `room`: width through height of the place for the picture, `video`: of the video itself (0: not
    /// known yet).
    pub fn options(&self, room: f64, video: f64) -> Vec<(&'static str, String)> {
        let video = if self.turn % 180 == 90 && video > 0.0 { 1.0 / video } else { video };
        // `panscan` makes the picture larger until nothing is black. Whether that fills the width or the height depends on
        // which of them was too small.
        let wider = video > room;
        let fills = match self.fit {
            Fit::Fill => true,
            Fit::Width => video > 0.0 && !wider,
            Fit::Height => video > 0.0 && wider,
            Fit::Whole | Fit::Original => false,
        };
        let yes = |on: bool| if on { "yes" } else { "no" }.to_string();
        let whole = |number: i32| number.clamp(-100, 100).to_string();
        vec![
            ("panscan", if fills { "1" } else { "0" }.into()),
            ("video-unscaled", yes(self.fit == Fit::Original)),
            ("video-zoom", format!("{:.4}", self.zoom.log2())),
            ("video-pan-x", format!("{:.4}", self.pan.0)),
            ("video-pan-y", format!("{:.4}", self.pan.1)),
            ("video-rotate", self.turn.to_string()),
            ("video-crop", self.crop.clone()),
            (
                "video-aspect-override",
                if ratio(&self.aspect).is_some() { self.aspect.clone() } else { "-1".into() },
            ),
            ("brightness", whole(self.brightness)),
            ("contrast", whole(self.contrast)),
            ("saturation", whole(self.saturation)),
            ("gamma", whole(self.gamma)),
            ("hue", whole(self.hue)),
            ("sharpen", format!("{:.2}", f64::from(self.sharpness.clamp(0, 100)) / 100.0)),
            // (First the noise: it would become stronger.)
            (
                "glsl-shaders",
                improve::together(&[
                    crate::noise::file(self.noise),
                    improve::file(self.improve, self.improve_strength),
                ]),
            ),
            ("deband", yes(self.smooth_bands)),
            ("deinterlace", ["auto", "yes", "no"][self.combs()].into()),
            // The filters need the pictures in the memory; without them they stay on the graphics card.
            ("hwdec", if self.needs_filters() { "auto-copy" } else { "auto" }.into()),
            ("vf", self.filters()),
        ]
    }
}

/// What `cropdetect` of ffmpeg has found, as `crop`. `None`: there are no black bars.
pub fn without_bars(found: &str, width: f64, height: f64) -> Option<String> {
    let found: std::collections::BTreeMap<String, String> = serde_json::from_str(found).ok()?;
    let number = |name: &str| found.get(&format!("lavfi.cropdetect.{name}"))?.parse::<f64>().ok();
    let (w, h, x, y) = (number("w")?, number("h")?, number("x")?, number("y")?);
    // A dark scene: nearly everything would be cut off. And one or two lines are no bars.
    let sensible = w >= width * 0.3 && h >= height * 0.3 && x >= 0.0 && y >= 0.0;
    let bars = width - w >= 8.0 || height - h >= 8.0;
    (sensible && bars).then(|| format!("{w}x{h}+{x}+{y}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_to_a_ratio() {
        let cut = |look: &mut Look, to: &str, size, shown| {
            look.cut_to(to, size, shown);
            look.crop.clone()
        };
        let mut look = Look::default();
        assert_eq!(cut(&mut look, "4:3", (1920.0, 1080.0), 16.0 / 9.0), "1440x1080+240+0");
        // From one to the next: what is seen now is cut already.
        assert_eq!(cut(&mut look, "2.35:1", (1920.0, 1080.0), 4.0 / 3.0), "1920x818+0+131");
        assert_eq!((cut(&mut look, "", (1920.0, 1080.0), 2.35), look.crop_to.as_str()), (String::new(), ""));
        // A DVD: 720 × 576 that is seen as 16:9.
        assert_eq!(cut(&mut look, "4:3", (720.0, 576.0), 16.0 / 9.0), "540x576+90+0");
        let mut wrong = Look { aspect: "4:3".into(), ..Look::default() };
        assert_eq!(cut(&mut wrong, "4:3", (720.0, 576.0), 1.0), "720x576+0+0");
        assert_eq!(option(&wrong, 1.0, 1.0, "video-aspect-override"), "4:3");
        assert_eq!(option(&Look::default(), 1.0, 1.0, "video-aspect-override"), "-1");
        assert_eq!(wrong.for_all(), Look::default());
        assert!(RATIOS[1..].iter().all(|text| ratio(text).is_some()) && ratio("1:0").is_none());
    }

    fn option(look: &Look, room: f64, video: f64, name: &str) -> String {
        look.options(room, video).into_iter().find(|(other, _)| *other == name).unwrap().1
    }

    #[test]
    fn width_and_height_fill_only_the_side_that_is_meant() {
        let panscan = |fit, room, video| option(&Look { fit, ..Look::default() }, room, video, "panscan");
        // A film in cinema format in a usual window has black above and below.
        assert_eq!(panscan(Fit::Whole, 1.78, 2.4), "0");
        assert_eq!(panscan(Fit::Fill, 1.78, 2.4), "1");
        assert_eq!(panscan(Fit::Width, 1.78, 2.4), "0");
        assert_eq!(panscan(Fit::Height, 1.78, 2.4), "1");
        // Old television in the same window has it at the sides.
        assert_eq!(panscan(Fit::Width, 1.78, 1.33), "1");
        assert_eq!(panscan(Fit::Height, 1.78, 1.33), "0");
        // Turned, the wide one is a high one.
        let turned = Look { fit: Fit::Width, turn: 90, ..Look::default() };
        assert_eq!(option(&turned, 1.78, 2.4, "panscan"), "1");
    }

    #[test]
    fn filters_only_when_they_are_needed() {
        let mut look = Look::default();
        assert_eq!(
            (option(&look, 1.0, 1.0, "vf"), option(&look, 1.0, 1.0, "hwdec")),
            ("".into(), "auto".into())
        );
        (look.eyes, look.swap_eyes, look.mirror) = (Eyes::Beside, true, true);
        assert_eq!(option(&look, 1.0, 1.0, "vf"), "@exo-eyes:stereo3d=sbs2r:arcd,@exo-mirror:hflip");
        assert_eq!(option(&look, 1.0, 1.0, "hwdec"), "auto-copy");
        // The usual one for all videos has none of it.
        assert_eq!(look.for_all(), Look::default());
    }

    #[test]
    fn combs_by_themselves_always_or_never() {
        let mut look = Look::default();
        let mut told = Vec::new();
        for how in [0, 1, 2, 0] {
            look.set_combs(how);
            assert_eq!(look.combs(), how);
            told.push(option(&look, 1.0, 1.0, "deinterlace"));
        }
        assert_eq!(told, ["auto", "yes", "no", "auto"]);
    }

    #[test]
    fn zoom_comes_back_to_the_middle() {
        let mut look = Look { pan: (0.2, 0.1), ..Look::default() };
        look.change_zoom(true);
        assert!(look.zoom > 1.09 && look.pan == (0.2, 0.1));
        look.change_zoom(false);
        assert_eq!((look.zoom, look.pan), (1.0, (0.0, 0.0)));
        look.turn_by(-90);
        assert_eq!(look.turn, 270);
        look.turn_by(180);
        assert_eq!(look.turn, 90);
    }

    #[test]
    fn bars_are_found_but_not_in_the_dark() {
        let found = |w: u32, h: u32, x: u32, y: u32| {
            let text = format!(
                r#"{{"lavfi.cropdetect.x1":"0","lavfi.cropdetect.w":"{w}","lavfi.cropdetect.h":"{h}","lavfi.cropdetect.x":"{x}","lavfi.cropdetect.y":"{y}"}}"#
            );
            without_bars(&text, 1920.0, 1080.0)
        };
        assert_eq!(found(1920, 800, 0, 140).as_deref(), Some("1920x800+0+140"));
        assert_eq!(found(1920, 1078, 0, 0), None);
        assert_eq!(found(300, 60, 800, 500), None);
        assert_eq!(without_bars("{}", 1920.0, 1080.0), None);
    }

    #[test]
    fn an_older_look_can_be_read() {
        let look: Look = serde_json::from_str(r#"{"brightness":12,"fit":"fill","gone":1}"#).unwrap();
        assert_eq!(look, Look { brightness: 12, fit: Fit::Fill, ..Look::default() });
    }
}
