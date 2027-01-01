//! The picture in the window of mpv (src/hdr.rs): when it goes there and when it comes back, and what is pressed there. The player stays
//! the same, so nothing is opened anew. Whatever needs our own window (panels, questions) brings the picture back.
use super::{fill_monitor, App};
use crate::drawn_bar::{self, Hit, View, HEIGHT};
use crate::hdr::{self, Output};
use crate::keys::Wish;
use crate::player::{State, LOUDEST};
use crate::playlist::Repeat;
use crate::{toolbar, Act, Bar, MainWindow, Words};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// So long the bar is seen after the mouse was moved.
const SEEN: Duration = Duration::from_millis(2500);
/// So long mpv may need until its window is there.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Default)]
enum Monitor {
    #[default]
    Unknown,
    Looking(Receiver<Option<String>>),
    Known(Option<String>),
}

#[derive(Default)]
pub struct Hdr {
    /// Since when the picture is there.
    on: Cell<Option<Instant>>,
    monitor: RefCell<Monitor>,
    /// It has not worked: not again until full screen ends.
    failed: Cell<bool>,
    /// The monitor really gets HDR.
    sure: Cell<bool>,
    /// When it came back.
    back: Cell<Option<Instant>>,
    mouse: Cell<(f64, f64)>,
    moved: Cell<Option<Instant>>,
    /// The slider that is held: the one of the volume, or of the position.
    held: Cell<Option<bool>>,
    drawn: RefCell<String>,
}

/// Something in our window waits for the user.
fn is_busy(window: &MainWindow) -> bool {
    window.get_panel() != 0
        || window.get_info_open()
        || window.get_asking_time()
        || window.get_asking_address()
        || window.get_cutting()
        || !window.get_question().is_empty()
}

/// It opens another window, or something that lies in ours beside the picture.
fn leaves(what: Act) -> bool {
    matches!(
        what,
        Act::Open
            | Act::AddFiles
            | Act::OpenFolder
            | Act::SaveList
            | Act::AddAudio
            | Act::AddSubtitle
            | Act::Settings
            | Act::Guide
            | Act::About
            | Act::Plugins
            | Act::Recorder
            | Act::Convert
            | Act::FindSubtitles
            | Act::Cut
            | Act::ShowList
            | Act::ShowPicture
            | Act::OnlyVideo
    )
}

impl Hdr {
    /// The bar is seen in the window of mpv.
    pub fn shows_bar(&self) -> bool {
        self.held.get().is_some() || self.moved.get().is_some_and(|moved| moved.elapsed() < SEEN)
    }

    /// The position is just being chosen in the window of mpv.
    pub fn holds_position(&self) -> bool {
        self.held.get() == Some(false)
    }
}

impl App {
    pub fn is_in_own_window(&self) -> bool {
        self.hdr.on.get().is_some()
    }

    /// Ten times a second, and after each key.
    pub fn watch_hdr(&self, window: &MainWindow, state: &State) {
        let output = self.settings.borrow().hdr_output;
        let gamma = state.detail("video-params/gamma");
        let full = window.get_full() && !window.window().is_minimized();
        if let Some(since) = self.hdr.on.get() {
            // (While it changes nothing is known about the picture for a moment.)
            let other = state.file.is_none() || state.is_music() || !(gamma.is_empty() || hdr::is_hdr(gamma));
            if !full || other || output == Output::Never || is_busy(window) || self.cast_state().is_some() {
                self.leave_hdr(window);
            } else {
                self.check_hdr(window, state, since);
            }
            return;
        }
        self.after_hdr(state);
        if !full {
            self.hdr.monitor.take();
            self.hdr.failed.set(false);
            return;
        }
        let wanted =
            output != Output::Never && !self.settings.borrow().draw_by_processor && hdr::is_hdr(gamma);
        if !wanted || state.opening || self.hdr.failed.get() || is_busy(window) || self.cast_state().is_some()
        {
            return;
        }
        let mut monitor = self.hdr.monitor.borrow_mut();
        match &*monitor {
            Monitor::Unknown => {
                *monitor = Monitor::Looking(hdr::look(window.window(), output == Output::Always))
            }
            Monitor::Looking(looking) => {
                if let Ok(found) = looking.try_recv() {
                    *monitor = Monitor::Known(found);
                }
            }
            Monitor::Known(None) => {}
            Monitor::Known(Some(name)) => {
                let name = name.clone();
                drop(monitor);
                self.enter_hdr(&name);
            }
        }
    }

    fn enter_hdr(&self, monitor: &str) {
        self.hdr.on.set(Some(Instant::now()));
        self.hdr.sure.set(false);
        self.hdr.back.set(None);
        self.hdr.held.set(None);
        self.hdr.moved.set(None);
        self.player.to_own_window(monitor);
    }

    pub fn leave_hdr(&self, window: &MainWindow) {
        if self.hdr.on.take().is_none() {
            return;
        }
        self.hdr.drawn.borrow_mut().clear();
        self.hdr.back.set(Some(Instant::now()));
        self.player.back_from_own_window();
        if !window.window().is_minimized() {
            crate::picture::come_forward(window);
        }
    }

    /// When mpv could not open its window it gives up the picture: then it has to be chosen again.
    fn after_hdr(&self, state: &State) {
        let Some(back) = self.hdr.back.get().filter(|back| back.elapsed() > Duration::from_millis(1200))
        else {
            return;
        };
        if state.detail("current-vo") == "libmpv" || state.file.is_none() || back.elapsed() > PATIENCE * 2 {
            self.hdr.back.set(None);
        } else {
            self.hdr.back.set(Some(Instant::now()));
            self.player.mpv().set("vid", &self.video_track());
        }
    }

    fn check_hdr(&self, window: &MainWindow, state: &State, since: Instant) {
        if !self.hdr.sure.get() {
            let there = state.detail("current-vo") == "gpu-next";
            let target = state.detail("video-target-params/gamma");
            // (For trials: a monitor without HDR.)
            let pretends = std::env::var_os("EXOMOTION_TRY_HDR").is_some();
            let good = hdr::is_hdr(target) || (pretends && !target.is_empty());
            if there && good {
                self.hdr.sure.set(true);
                window.invoke_show_note(window.global::<Words>().invoke_hdr_output(true));
            } else if since.elapsed() > PATIENCE {
                self.hdr.failed.set(true);
                self.leave_hdr(window);
                window.invoke_show_note(window.global::<Words>().invoke_hdr_output(false));
                return;
            }
        }
        self.draw_bar(window, state);
    }

    fn view(&self, window: &MainWindow, state: &State) -> View {
        let number = |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0);
        let (width, height) = (number("osd-width"), number("osd-height"));
        let settings = self.settings.borrow();
        let list = self.list.borrow();
        let mut lit = Vec::new();
        if list.is_shuffled() {
            lit.push("shuffle".into());
        }
        if list.repeat != Repeat::Off {
            lit.push("repeat".into());
        }
        let position = f64::from(window.get_position());
        View {
            width: if height > 0.0 { width / height * HEIGHT } else { 1920.0 },
            buttons: toolbar::chosen(&settings.bar, toolbar::CONTROLS),
            playing: window.get_playing(),
            muted: state.muted,
            volume: f64::from(window.get_volume()),
            loudest: LOUDEST,
            position: (state.duration > 0.0).then(|| position / state.duration),
            times: window.get_times().into(),
            lit,
            bar: self.hdr.shows_bar(),
            note: Some(window.get_note())
                .filter(|note| !note.is_empty())
                .unwrap_or(window.get_toast())
                .into(),
            mouse: self.hdr.mouse.get(),
        }
    }

    fn draw_bar(&self, window: &MainWindow, state: &State) {
        let view = self.view(window, state);
        let lines = drawn_bar::lines(&view);
        if *self.hdr.drawn.borrow() != lines {
            let width = view.width.round().to_string();
            let kind = if lines.is_empty() { "none" } else { "ass-events" };
            let height = HEIGHT.to_string();
            self.player.mpv().command(&["osd-overlay", "1", kind, &lines, &width, &height, "0", "no", "no"]);
            self.hdr.drawn.replace(lines);
        }
    }

    /// What was done in the window of mpv: `script-binding` tells the state of the key and its name, or it is the place of the mouse.
    pub fn own_window_told(self: &Rc<App>, words: &[String]) {
        let Some(window) = self.window.upgrade().filter(|_| self.is_in_own_window()) else { return };
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["mouse", place] => self.mouse_in_own_window(&window, place),
            ["key-binding", _, how, name, ..] => self.key_in_own_window(&window, how, name),
            _ => return,
        }
        self.refresh();
        self.watch_hdr(&window, &self.player.state());
    }

    fn mouse_in_own_window(&self, window: &MainWindow, place: &str) {
        #[derive(serde::Deserialize)]
        struct Place {
            x: f64,
            y: f64,
            #[serde(default)]
            hover: bool,
        }
        let Ok(place) = serde_json::from_str::<Place>(place) else { return };
        let state = self.player.state();
        let height = state.detail("osd-height").parse::<f64>().unwrap_or(0.0);
        if height <= 0.0 {
            return;
        }
        let mouse = (place.x / height * HEIGHT, place.y / height * HEIGHT);
        if self.hdr.mouse.replace(mouse) == mouse {
            return;
        }
        if place.hover {
            self.hdr.moved.set(Some(Instant::now()));
        }
        if let Some(volume) = self.hdr.held.get() {
            let to = drawn_bar::slider_at(&self.view(window, &state), mouse.0, volume);
            if volume {
                self.set_volume(to);
            } else {
                window.set_position((to * state.duration) as f32);
                self.player.drag(to * state.duration);
            }
        }
    }

    fn key_in_own_window(self: &Rc<App>, window: &MainWindow, how: &str, name: &str) {
        let (down, up) = (how.starts_with(['d', 'p']), how.starts_with('u'));
        let state = self.player.state();
        match name {
            "MBTN_LEFT" if down => {
                self.hdr.moved.set(Some(Instant::now()));
                match drawn_bar::hit(&self.view(window, &state), self.hdr.mouse.get()) {
                    Hit::Button(id) => {
                        self.act_in_own_window(window, window.global::<Bar>().invoke_act(id.into()))
                    }
                    Hit::Position(part) => {
                        self.hdr.held.set(Some(false));
                        window.set_position((part * state.duration) as f32);
                        self.player.drag(part * state.duration);
                    }
                    Hit::Volume(to) => {
                        self.hdr.held.set(Some(true));
                        self.set_volume(to);
                    }
                    Hit::Bar | Hit::Nothing => {}
                }
            }
            "MBTN_LEFT" if up => {
                if self.hdr.held.take() == Some(false) {
                    self.go_to(f64::from(window.get_position()));
                }
            }
            "MBTN_LEFT_DBL" if down => {
                match drawn_bar::hit(&self.view(window, &state), self.hdr.mouse.get()) {
                    Hit::Nothing => fill_monitor(window, false),
                    Hit::Volume(_) => self.set_volume(100.0),
                    _ => {}
                }
            }
            "WHEEL_UP" if !up => self.act(Act::Louder),
            "WHEEL_DOWN" if !up => self.act(Act::Quieter),
            "CLOSE_WIN" => fill_monitor(window, false),
            _ if up || how.chars().nth(1) == Some('m') => {}
            _ => {
                let wish =
                    hdr::key(name).and_then(|key| self.keys.borrow().find(&key)).map(|command| command.wish);
                match wish {
                    Some(Wish::Act(what)) => self.act_in_own_window(window, what),
                    Some(Wish::Jump(seconds)) => self.jump(seconds),
                    None => {}
                }
            }
        }
    }

    fn act_in_own_window(self: &Rc<App>, window: &MainWindow, what: Act) {
        if leaves(what) {
            fill_monitor(window, false);
            self.leave_hdr(window);
            if what == Act::OnlyVideo {
                return;
            }
        }
        self.act(what);
    }
}
