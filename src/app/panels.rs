//! The panels for the sound and the subtitles, the second subtitles, and the small picture over the slider.
use super::App;
use crate::drawn_bar;
use crate::painter::Scene;
use crate::player::{clock, State};
use crate::preview::{Previews, Wish};
use crate::skin::Rgb;
use crate::sound::{Sound, CHANNELS, MOST, PRESETS};
use crate::subtitles::{Frame, SubtitleLook, WHOLE};
use crate::tracks::{Kind, Track};
use crate::{MainWindow, SoundValues, SubtitleValues, Words};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

/// So much is left free between the subtitles and the controls.
const GAP: f32 = 10.0;

pub fn color(typed: &str, usual: u8) -> slint::Color {
    let Rgb([r, g, b]) = Rgb::typed(typed).unwrap_or(Rgb([usual; 3]));
    slint::Color::from_rgb_u8(r, g, b)
}

pub fn text(color: slint::Color) -> String {
    Rgb([color.red(), color.green(), color.blue()]).text()
}

impl App {
    // The sound

    /// Shows the sound of this video in its panel. The player gets it with the next `fit_sound`.
    pub fn show_sound(&self, window: &MainWindow) {
        let watching = self.watching.borrow();
        let sound = &watching.sound;
        let bands = sound.own_bands.unwrap_or(self.settings.borrow().bands);
        // (Only what is different: a slider that is being moved must not be made anew.)
        for (at, gain) in bands.into_iter().enumerate() {
            if self.bands.row_data(at) != Some(gain) {
                self.bands.set_row_data(at, gain);
            }
        }
        window.set_sound(SoundValues {
            level: sound.level,
            channels: CHANNELS.iter().position(|channels| *channels == sound.channels).unwrap_or(0) as i32,
            own: sound.own_bands.is_some(),
            preset: PRESETS.iter().position(|preset| *preset == bands).map_or(-1, |at| at as i32),
        });
    }

    /// Ten times a second. Every change interrupts the sound for a moment, so it waits until the slider stands still.
    pub fn fit_sound(&self) {
        let now = (self.watching.borrow().sound.clone(), self.settings.borrow().bands);
        if self.sound_before.replace(now.clone()) == now {
            self.player.set_sound(&now.0, &now.1);
        }
    }

    pub fn change_sound(&self, change: impl FnOnce(&mut Sound)) {
        change(&mut self.watching.borrow_mut().sound);
        if let Some(window) = self.window.upgrade() {
            self.show_sound(&window);
        }
    }

    /// The equalizer of this video, or the one for all.
    fn change_bands(&self, change: impl FnOnce(&mut crate::sound::Bands)) {
        match &mut self.watching.borrow_mut().sound.own_bands {
            Some(own) => change(own),
            None => change(&mut self.settings.borrow_mut().bands),
        }
        if let Some(window) = self.window.upgrade() {
            self.show_sound(&window);
        }
    }

    pub fn set_band(&self, at: i32, gain: i32) {
        self.change_bands(|bands| {
            if let Some(band) = bands.get_mut(at as usize) {
                *band = gain.clamp(-MOST, MOST);
            }
        });
    }

    pub fn set_preset(&self, number: i32) {
        if let Some(preset) = PRESETS.get(number as usize) {
            self.change_bands(|bands| *bands = *preset);
        }
    }

    pub fn take_sound(&self, values: &SoundValues) {
        let all = self.settings.borrow().bands;
        self.change_sound(|sound| {
            sound.level = values.level;
            sound.channels = CHANNELS.get(values.channels as usize).copied().unwrap_or_default();
            // It begins with the one for all.
            sound.own_bands = values.own.then(|| sound.own_bands.unwrap_or(all));
        });
    }

    pub fn toggle_level(&self, window: &MainWindow) {
        self.change_sound(|sound| sound.level = !sound.level);
        window.invoke_show_note(window.global::<Words>().invoke_level(window.get_sound().level));
    }

    pub fn make_sound_usual(&self) {
        let sound = self.watching.borrow().sound.for_all();
        self.settings.borrow_mut().sound = sound;
        self.settings.borrow().save();
    }

    // The subtitles

    pub fn show_subtitle_look(&self, window: &MainWindow) {
        let settings = self.settings.borrow();
        let look = &settings.subtitle_look;
        window.set_subtitle_look(SubtitleValues {
            size: look.size,
            place: look.place,
            line_height: look.line_height,
            font: look.font.as_str().into(),
            colour: look.colour,
            own_colour: color(&look.own_colour, 255),
            bold: look.bold,
            italic: look.italic,
            outline: look.outline,
            shadow: look.shadow,
            shadow_color: color(&look.shadow_color, 0),
            shadow_opacity: look.shadow_opacity,
            shadow_size: look.shadow_size,
            on_box: look.on_box,
            box_color: color(&look.box_color, 0),
            box_opacity: look.box_opacity,
            box_round: look.box_round,
        });
    }

    /// The panel is opened: it wants to know which fonts there are.
    pub fn offer_fonts(&self, window: &MainWindow) {
        let Some(names) = crate::fonts::known().filter(|_| crate::fonts::is_usual_known()) else {
            // (That takes a moment.)
            let weak = window.as_weak();
            std::thread::spawn(move || {
                crate::fonts::look();
                crate::fonts::usual();
                let _ = weak.upgrade_in_event_loop(|window| window.invoke_fonts_found());
            });
            return;
        };
        let font = self.settings.borrow().subtitle_look.font.trim().to_string();
        let mut all = vec![window.global::<Words>().invoke_usual_font()];
        // (One that is not there, or not any more: it stays chosen.)
        if !font.is_empty() && !names.contains(&font) {
            all.push(font.as_str().into());
        }
        all.extend(names.iter().map(|name| name.as_str().into()));
        let at = if font.is_empty() { 0 } else { all.iter().position(|name| *name == font).unwrap_or(0) };
        window.set_font_at(at as i32);
        window.set_usual_font(crate::fonts::usual().into());
        window.set_fonts(ModelRc::new(VecModel::from(all)));
    }

    /// Something was changed in the panel or in the menu.
    pub fn take_subtitle_look(&self, values: &SubtitleValues) {
        let look = SubtitleLook {
            size: values.size,
            place: values.place,
            line_height: values.line_height,
            font: values.font.as_str().into(),
            colour: values.colour,
            own_colour: text(values.own_colour),
            bold: values.bold,
            italic: values.italic,
            outline: values.outline,
            shadow: values.shadow,
            shadow_color: text(values.shadow_color),
            shadow_opacity: values.shadow_opacity,
            shadow_size: values.shadow_size,
            on_box: values.on_box,
            box_color: text(values.box_color),
            box_opacity: values.box_opacity,
            box_round: values.box_round,
        };
        self.use_subtitle_look(look);
        self.tell_subtitle_page();
    }

    pub fn use_subtitle_look(&self, look: SubtitleLook) {
        self.player.set_subtitle_look(&look);
        self.settings.borrow_mut().subtitle_look = look;
        if let Some(window) = self.window.upgrade() {
            self.place_subtitles(&window, &self.player.state());
        }
    }

    /// Ten times a second, and when the controls come or go: the subtitles stay above the controls while those lie over the picture, and
    /// while the panel for their look is open there is something to look at, also where the film has none.
    pub fn place_subtitles(&self, window: &MainWindow, state: &State) {
        let (area, number) =
            (super::area(window), |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0));
        let (wide, high) = (number("osd-width"), number("osd-height").max(1.0));
        // Linux: mpv draws only where the picture is. The others: on the whole window, below its bars.
        let (whole, lower) = if cfg!(target_os = "linux") {
            (area.height, area.height)
        } else {
            (area.window_height, area.y + area.height)
        };
        // (Then they stay inside the video, see src/picture/gl.rs.)
        let inside = !cfg!(target_os = "linux") && area.has_bars();
        let frame = if inside {
            Frame {
                top: number("osd-dimensions/mt") / high,
                bottom: 1.0 - number("osd-dimensions/mb") / high,
            }
        } else {
            Frame { top: 0.0, bottom: 1.0 }
        };
        let covered = window.get_covered();
        let free = if self.is_in_own_window() {
            self.hdr.shows_bar().then_some(drawn_bar::TOP / drawn_bar::HEIGHT)
        } else {
            (covered > 0.0).then(|| f64::from((lower - covered - GAP) / whole.max(1.0)))
        };
        let look = self.settings.borrow().subtitle_look.clone();
        let place = frame.place(look.place, free);
        let told = (place, look.spacing(if wide > 0.0 { high } else { 0.0 }));
        if self.subtitle_place.replace(Some(told)) != Some(told) {
            self.player.place_subtitles(told.0, told.1);
        }
        let chosen = state.chosen(Kind::Subtitle);
        let seen = state.subtitles_shown && chosen.is_some() && !state.detail("sub-text/ass").is_empty();
        let second = state.tracks.iter().find(|track| track.is(Kind::Subtitle) && track.is_second());
        let own = |track: Option<&Track>| look.on_box && track.is_some_and(|track| !track.has_own_look());
        // (Without a film the window itself shows a sample: ui/panels.slint.)
        let sample = (self.shows_sample(window, state) && !seen)
            .then(|| window.global::<Words>().invoke_subtitle_sample().to_string());
        self.player.show_subtitles(Scene {
            place,
            frame,
            middle: (number("osd-dimensions/ml") + wide - number("osd-dimensions/mr")) / 2.0 / high,
            wide: wide / high,
            sample,
            clock: self.clock.borrow().clone().map(|text| {
                let (left, down) = self.clock_at.get();
                (text, wide / high * WHOLE - left, down)
            }),
            own: [state.subtitles_shown && own(chosen), own(second)],
            look,
        });
    }

    /// The panel for the look of the subtitles is open beside a film.
    pub fn shows_sample(&self, window: &MainWindow, state: &State) -> bool {
        window.get_panel() == 3
            && state.file.is_some()
            && !state.is_music()
            && self.cast_state().is_none()
            && !self.is_in_own_window()
    }

    /// A sentence is heard now, or it is read now. After both the subtitles come in time.
    pub fn mark(&self, window: &MainWindow, heard: bool) {
        let state = self.player.state();
        let words = window.global::<Words>();
        if state.chosen(Kind::Subtitle).is_none() {
            window.invoke_show_note(words.invoke_no_subtitles());
            return;
        }
        let later = self.in_time.borrow_mut().mark(heard, state.position);
        match later {
            Some(later) => self.delay(window, Kind::Subtitle, Some(later)),
            None => window.invoke_show_note(words.invoke_marked(heard)),
        }
    }

    // The small picture over the slider

    /// The mouse is over this place of the slider; negative: not any more.
    pub fn preview_at(&self, window: &MainWindow, at: f64) {
        if at < 0.0 {
            window.set_has_preview(false);
            window.set_preview_time("".into());
            return;
        }
        window.set_preview_time(clock(at).into());
        let state: State = self.player.state();
        let Some(file) = state.file.clone().filter(|file| !file.contains("://") && !state.is_music()) else {
            return;
        };
        let mut previews = self.previews.borrow_mut();
        let previews = previews.get_or_insert_with(|| {
            let weak = self.window.clone();
            Previews::start(move |picture| {
                let _ = weak.upgrade_in_event_loop(move |window| {
                    // (The mouse may be gone already.)
                    if !window.get_preview_time().is_empty() {
                        window.set_preview(Image::from_rgba8(picture));
                        window.set_has_preview(true);
                    }
                });
            })
        });
        let number = |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0);
        previews.wish(Wish { file, at, shape: number("dwidth") / number("dheight") });
    }
}
