//! Playing on another device (plugins/cast). While that lasts the player here stands still, and the usual buttons and keys work there.
use super::App;
use crate::player::clock;
use crate::playlist::Repeat;
use crate::plugins::{Worker, CAST};
use crate::talk_cast::{Answer, Device, Form, Order, Play};
use crate::tracks::Kind;
use crate::{Entry, MainWindow, Words};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;

/// What another device plays.
#[derive(Clone, Default)]
struct There {
    /// Its id and its name.
    device: (String, String),
    file: String,
    playing: bool,
    position: f64,
    /// From 0 to 1.
    volume: f64,
    muted: bool,
    /// The user has just moved something: what the device tells a moment later is still the old state.
    until: Option<std::time::Instant>,
}

#[derive(Default)]
pub struct Cast {
    worker: RefCell<Option<Worker<Answer>>>,
    devices: RefCell<Vec<Device>>,
    there: RefCell<Option<There>>,
    searching: Cell<bool>,
}

impl App {
    fn tell_cast(&self, order: &Order) -> Result<(), String> {
        let mut worker = self.cast.worker.borrow_mut();
        if worker.is_none() {
            let plugin = self.plugin(CAST).ok_or("plugins/cast")?;
            *worker = Some(Worker::start(&plugin.path()?)?);
        }
        let good = worker.as_mut().is_some_and(|worker| worker.say(order));
        good.then_some(()).ok_or_else(|| "the plugin has ended".into())
    }

    pub fn look_for_devices(&self, window: &MainWindow) {
        if self.cast.searching.get() {
            return;
        }
        match self.tell_cast(&Order::Search) {
            Ok(()) => self.cast.searching.set(true),
            Err(reason) => self.cast_failed(window, &reason),
        }
        self.show_devices(window);
    }

    fn show_devices(&self, window: &MainWindow) {
        let there = self.cast.there.borrow().as_ref().map(|there| there.device.0.clone()).unwrap_or_default();
        let entry = |device: &Device| Entry {
            name: device.name.as_str().into(),
            id: device.id.as_str().into(),
            chosen: device.id == there,
        };
        let all: Vec<Entry> = self.cast.devices.borrow().iter().map(entry).collect();
        window.set_devices(ModelRc::new(VecModel::from(all)));
        window.set_searching(self.cast.searching.get());
    }

    fn cast_failed(&self, window: &MainWindow, reason: &str) {
        window.invoke_tell(window.global::<Words>().invoke_cast_failed(reason.into()), 2, "".into());
    }

    /// Only files of this computer: the device could not reach others.
    pub fn play_on(&self, window: &MainWindow, id: &str) {
        let name = self
            .cast
            .devices
            .borrow()
            .iter()
            .find(|device| device.id == id)
            .map(|device| device.name.clone());
        let Some(name) = name else { return };
        let state = self.player.state();
        let words = window.global::<Words>();
        let Some(file) = state.file.clone().filter(|file| Path::new(file).is_file()) else {
            return window.invoke_tell(words.invoke_only_files(), 3, "".into());
        };
        // Which track it is inside the file.
        let inside = |kind: Kind| {
            let mut tracks = state.tracks.iter().filter(|track| track.is(kind) && track.file().is_none());
            tracks.position(|track| track.is_main())
        };
        let subtitle = state.chosen(Kind::Subtitle).filter(|_| state.subtitles_shown);
        let tool = |name: &str| {
            super::cutter::tool(name).map_or(name.into(), |path| path.to_string_lossy().into_owned())
        };
        let order = Order::Play(Play {
            device: id.into(),
            ffmpeg: tool("ffmpeg"),
            ffprobe: tool("ffprobe"),
            path: file.clone(),
            title: state.title(),
            position: if state.ended { 0.0 } else { state.position },
            audio: inside(Kind::Audio).unwrap_or(0),
            subtitle: subtitle.and_then(|_| inside(Kind::Subtitle)),
            subtitle_file: subtitle.and_then(|track| track.file()).map(String::from),
        });
        match self.tell_cast(&order) {
            Ok(()) => {
                self.player.pause();
                let there = There {
                    device: (id.into(), name),
                    file,
                    playing: true,
                    position: state.position,
                    volume: 1.0,
                    ..There::default()
                };
                self.cast.there.replace(Some(there));
            }
            Err(reason) => self.cast_failed(window, &reason),
        }
        self.show_devices(window);
    }

    /// Back to this computer, at the same place. `plays`: it goes on at once.
    pub fn play_here(&self, window: &MainWindow, plays: bool) {
        let Some(there) = self.cast.there.take() else { return };
        let _ = self.tell_cast(&Order::Stop);
        if self.player.state().file.as_deref() == Some(there.file.as_str()) {
            self.player.go_to(there.position);
            if plays {
                self.player.play();
            }
        }
        self.show_devices(window);
    }

    /// The name of the device that plays now.
    pub fn cast_name(&self) -> Option<String> {
        self.cast.there.borrow().as_ref().map(|there| there.device.1.clone())
    }

    /// Playing, position, volume in percent, muted: as it is on the device.
    pub fn cast_state(&self) -> Option<(bool, f64, f64, bool)> {
        self.cast
            .there
            .borrow()
            .as_ref()
            .map(|there| (there.playing, there.position, there.volume * 100.0, there.muted))
    }

    /// `false`: nothing is played elsewhere, so it is for the player here.
    fn on_device(&self, change: impl FnOnce(&mut There) -> Order) -> bool {
        let mut there = self.cast.there.borrow_mut();
        let Some(there) = &mut *there else { return false };
        let order = change(there);
        there.until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1200));
        let _ = self.tell_cast(&order);
        true
    }

    // What the buttons, the keys, the media keys and the remote control do: there or here.

    pub fn toggle(&self) {
        let done = self.on_device(|there| {
            there.playing = !there.playing;
            if there.playing {
                Order::GoOn
            } else {
                Order::Pause
            }
        });
        if !done {
            self.player.toggle();
        }
    }

    pub fn set_playing(&self, on: bool) {
        let now = self.cast.there.borrow().as_ref().map(|there| there.playing);
        match now {
            Some(now) if now != on => self.toggle(),
            Some(_) => {}
            None if on => self.player.toggle(),
            None => self.player.pause(),
        }
    }

    pub fn go_to(&self, to: f64) {
        let done = self.on_device(|there| {
            there.position = to.max(0.0);
            Order::GoTo { position: there.position }
        });
        if !done {
            self.show_place();
            self.player.go_to(to);
        }
    }

    pub fn jump(&self, seconds: f64) {
        let now = self.cast.there.borrow().as_ref().map(|there| there.position);
        match now {
            Some(position) => self.go_to(position + seconds),
            None => {
                self.show_place();
                self.player.jump(seconds);
            }
        }
    }

    /// In percent.
    pub fn set_volume(&self, percent: f64) {
        let done = self.on_device(|there| {
            there.volume = (percent / 100.0).clamp(0.0, 1.0);
            Order::Volume { value: there.volume }
        });
        if !done {
            self.player.set_volume(percent);
            self.show_volume();
        }
    }

    pub fn toggle_mute(&self) {
        let done = self.on_device(|there| {
            there.muted = !there.muted;
            Order::Mute { on: there.muted }
        });
        if !done {
            self.player.toggle_mute();
            self.show_volume();
        }
    }

    /// Ten times a second, after the window shows the player.
    pub fn watch_cast(&self) {
        let Some(window) = self.window.upgrade() else { return };
        loop {
            let heard = match &*self.cast.worker.borrow() {
                Some(worker) => worker.hear(),
                None => break,
            };
            match heard {
                Ok(Some(answer)) => self.hear_cast(&window, answer),
                Ok(None) => break,
                Err(()) => {
                    self.cast.worker.replace(None);
                    self.cast.searching.set(false);
                    self.play_here(&window, false);
                    // (Not started anew only to be told to stop.)
                    self.cast.worker.replace(None);
                    break;
                }
            }
        }
        let there = self.cast.there.borrow().clone();
        window.set_casting(there.as_ref().map(|there| there.device.1.clone()).unwrap_or_default().into());
        let Some(there) = there else { return };
        let state = self.player.state();
        match &state.file {
            // Another one was opened here: it goes there, too.
            Some(file) if *file != there.file => {
                if state.duration > 0.0 && !state.opening {
                    if Path::new(file).is_file() {
                        self.play_on(&window, &there.device.0);
                    } else {
                        self.cast.there.replace(None);
                        let _ = self.tell_cast(&Order::Stop);
                        self.player.play();
                    }
                }
                return;
            }
            None => return self.play_here(&window, false),
            _ => {}
        }
        window.set_playing(there.playing);
        window.set_muted(there.muted);
        window.set_volume((there.volume * 100.0) as f32);
        if !window.get_dragging() {
            window.set_position(there.position as f32);
            window.set_times(format!("{} / {}", clock(there.position), clock(state.duration)).into());
        }
    }

    fn hear_cast(&self, window: &MainWindow, answer: Answer) {
        match answer {
            Answer::Devices { devices } => {
                self.cast.devices.replace(devices);
                self.show_devices(window);
            }
            Answer::Searched => {
                self.cast.searching.set(false);
                self.show_devices(window);
            }
            Answer::Begins { form } => {
                if form == Form::Converted {
                    window.invoke_tell(window.global::<Words>().invoke_cast_converts(), 0, "".into());
                }
            }
            Answer::State { playing, waits, position, volume, muted } => {
                if let Some(there) = &mut *self.cast.there.borrow_mut() {
                    if !waits && there.until.is_none_or(|until| until < std::time::Instant::now()) {
                        (there.playing, there.position) = (playing, position);
                        (there.volume, there.muted) = (volume, muted);
                    }
                }
            }
            Answer::Ended => {
                let (repeat, music) = (self.list.borrow().repeat, self.player.state().is_music());
                let device = self.cast.there.borrow().as_ref().map(|there| there.device.0.clone());
                match (repeat, device) {
                    (Repeat::One, Some(device)) => {
                        self.player.go_to(0.0);
                        self.play_on(window, &device);
                    }
                    (Repeat::Off, _) if !music => self.play_here(window, false),
                    _ if self.list.borrow().has_next() => self.go_next(true),
                    _ => self.play_here(window, false),
                }
            }
            Answer::Stopped => {
                // (After our own "stop" there is nothing left here.)
                self.play_here(window, false);
            }
            Answer::Failed { reason } => {
                self.cast_failed(window, &reason);
                self.play_here(window, false);
            }
        }
    }

    pub fn end_cast(&self) {
        drop(self.cast.worker.take());
    }
}
