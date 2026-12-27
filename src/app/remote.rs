//! The remote control for phones (plugins/remote). It is off until the user switches it on in the settings.
use super::{options, App};
use crate::plugins::{Worker, REMOTE};
use crate::talk_remote::{Answer, Choice, Order, Pressed, State, Ways};
use crate::tracks::{Kind, Track};
use crate::{Act, RemotePorts, RemoteWays, SettingsWindow};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Remote {
    worker: RefCell<Option<Worker<Answer>>>,
    /// The address of the page, and its QR code.
    address: RefCell<String>,
    picture: RefCell<Vec<String>>,
    problem: RefCell<String>,
    /// Each way that is open for apps, its address and its port.
    opened: RefCell<Vec<(String, String, u16)>>,
    told: Cell<Option<Instant>>,
}

/// Six digits that nobody can guess. (The hasher of Rust begins with random numbers of the system.)
pub fn new_code() -> String {
    format!("{:06}", std::collections::hash_map::RandomState::new().build_hasher().finish() % 1_000_000)
}

/// Dark points on a light ground with a light edge, each some pixels large.
fn draw(rows: &[String]) -> Image {
    const LARGE: usize = 6;
    const EDGE: usize = 4;
    let side = (rows.len() + 2 * EDGE) * LARGE;
    let mut picture = SharedPixelBuffer::<Rgba8Pixel>::new(side as u32, side as u32);
    for (at, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        let place = |at: usize| (at / LARGE).checked_sub(EDGE);
        let dark = place(at % side).zip(place(at / side)).and_then(|(x, y)| rows.get(y)?.as_bytes().get(x));
        let light = if dark == Some(&b'1') { 0 } else { 255 };
        *pixel = Rgba8Pixel { r: light, g: light, b: light, a: 255 };
    }
    Image::from_rgba8(picture)
}

impl App {
    /// Starts it, stops it, or starts it with another code: as the settings say.
    pub fn fit_remote(&self) {
        // (Its end is also the end of everything that it gives out.)
        drop(self.remote.worker.take());
        self.forget_places();
        self.remote.problem.borrow_mut().clear();
        let settings = self.settings.borrow().remote.clone();
        if let (true, Some(plugin)) = (settings.on, self.plugin(REMOTE)) {
            let started = plugin.path().and_then(|path| Worker::start(&path)).and_then(|mut worker| {
                let order =
                    Order::Start { port: settings.port, code: settings.code.clone(), ways: settings.ways };
                worker.say(&order).then_some(worker).ok_or_else(|| "the plugin has ended".into())
            });
            match started {
                Ok(worker) => drop(self.remote.worker.replace(Some(worker))),
                Err(reason) => drop(self.remote.problem.replace(reason)),
            }
        }
        self.show_remote();
    }

    fn forget_places(&self) {
        self.remote.address.borrow_mut().clear();
        self.remote.picture.borrow_mut().clear();
        self.remote.opened.borrow_mut().clear();
    }

    /// In the settings window, if it is there.
    pub fn show_remote(&self) {
        let options = self.options.borrow();
        let Some(window) = &*options else { return };
        let settings = self.settings.borrow();
        window.set_remote_on(settings.remote.on);
        window.set_remote_code(settings.remote.code.as_str().into());
        let ways = settings.remote.ways;
        window.set_remote_ways(RemoteWays {
            page: ways.page,
            kodi: ways.kodi,
            vlc: ways.vlc,
            mpd: ways.mpd,
            mpc: ways.mpc,
        });
        window.set_remote_can_page(!cfg!(windows));
        let opened = self.remote.opened.borrow();
        let port = |way: &str| opened.iter().find(|one| one.0 == way).map_or(0, |one| i32::from(one.2));
        window.set_remote_host(opened.first().map(|one| one.1.as_str()).unwrap_or_default().into());
        window.set_remote_ports(RemotePorts {
            kodi: port("kodi"),
            vlc: port("vlc"),
            mpd: port("mpd"),
            mpc: port("mpc"),
        });
        window.set_remote_address(self.remote.address.borrow().as_str().into());
        window.set_remote_problem(self.remote.problem.borrow().as_str().into());
        let picture = self.remote.picture.borrow();
        window.set_remote_picture(if picture.is_empty() { Image::default() } else { draw(&picture) });
    }

    pub fn connect_remote(self: &Rc<App>, window: &SettingsWindow) {
        let app = self.clone();
        window.on_remote_changed(move |on, code| {
            {
                let mut settings = App::remote_settings(&app);
                (settings.on, settings.code) = (on, code.trim().chars().take(40).collect());
                // Without a code only when that was wanted: the first time there is always one.
                if on && settings.code.is_empty() && !settings.known {
                    settings.code = new_code();
                }
                settings.known |= on;
            }
            app.settings.borrow().save();
            app.fit_remote();
        });
        let app = self.clone();
        window.on_remote_ways_changed(move |ways| {
            let RemoteWays { page, kodi, vlc, mpd, mpc } = ways;
            App::remote_settings(&app).ways = Ways { page, kodi, vlc, mpd, mpc };
            app.settings.borrow().save();
            app.fit_remote();
        });
        let app = self.clone();
        window.on_remote_new_code(move || {
            App::remote_settings(&app).code = new_code();
            app.settings.borrow().save();
            app.fit_remote();
        });
    }

    fn remote_settings(app: &App) -> std::cell::RefMut<'_, crate::settings::Remote> {
        std::cell::RefMut::map(app.settings.borrow_mut(), |settings| &mut settings.remote)
    }

    fn remote_state(&self) -> State {
        let state = self.player.state();
        let tracks = |kind: Kind| {
            let choice = |track: &Track| Choice {
                id: track.id.to_string(),
                name: track.name(),
                chosen: track.is_main() && (kind == Kind::Audio || state.subtitles_shown),
            };
            state.tracks.iter().filter(|track| track.is(kind)).map(choice).collect()
        };
        let list = self.list.borrow();
        let now = list.now().map(|item| item.id);
        let item = |item: &crate::playlist::Item| Choice {
            id: item.id.to_string(),
            name: crate::player::name(&item.file),
            chosen: now == Some(item.id),
        };
        let window = self.window.upgrade();
        // Another device plays: its state counts.
        let (playing, position, volume, muted) = self.cast_state().unwrap_or((
            state.file.is_some() && !state.paused && !state.ended,
            state.position,
            state.volume,
            state.muted,
        ));
        State {
            title: if state.file.is_some() { state.title() } else { String::new() },
            playing,
            position,
            duration: state.duration,
            volume,
            muted,
            speed: state.speed,
            full_screen: window.as_ref().is_some_and(|window| window.get_full()),
            device: self.cast_name().unwrap_or_default(),
            list: list.items.iter().map(item).collect(),
            audio: tracks(Kind::Audio),
            subtitles: tracks(Kind::Subtitle),
            language: window.map(|window| options::language(&window)).unwrap_or_default(),
        }
    }

    fn pressed(self: &Rc<App>, what: Pressed) {
        match what {
            Pressed::Toggle => self.act(Act::Toggle),
            Pressed::Resume => self.resume(),
            Pressed::Pause => self.set_playing(false),
            Pressed::Stop => self.act(Act::Stop),
            Pressed::Next => self.act(Act::NextFile),
            Pressed::Previous => self.act(Act::PreviousFile),
            Pressed::Mute => self.act(Act::Mute),
            Pressed::FullScreen => self.act(Act::FullScreen),
            Pressed::Jump { value } => self.jump(value.clamp(-3600.0, 3600.0)),
            Pressed::GoTo { value } => self.go_to(value.max(0.0)),
            Pressed::Volume { value } => self.set_volume(value.clamp(0.0, 200.0)),
            Pressed::Speed { value } if (0.25..=4.0).contains(&value) => self.player.set_speed(value),
            Pressed::Speed { .. } => {}
            Pressed::Play { id } => self.play_item(&id),
            // (Only the numbers of tracks and "no" are known to the player.)
            Pressed::Audio { id } if id.parse::<i64>().is_ok() => {
                self.chose_track(Kind::Audio);
                self.player.set_track(Kind::Audio, &id);
            }
            Pressed::Subtitle { id } if id == "no" || id.parse::<i64>().is_ok() => {
                self.chose_track(Kind::Subtitle);
                self.player.set_track(Kind::Subtitle, &id);
            }
            Pressed::Audio { .. } | Pressed::Subtitle { .. } => {}
        }
        // The phone sees at once what came of it.
        self.remote.told.set(None);
    }

    /// Ten times a second.
    pub fn watch_remote(self: &Rc<App>) {
        loop {
            let heard = match &*self.remote.worker.borrow() {
                Some(worker) => worker.hear(),
                None => return,
            };
            match heard {
                Ok(Some(Answer::Pressed(what))) => self.pressed(what),
                Ok(Some(Answer::Listens { address, picture })) => {
                    self.remote.address.replace(address);
                    self.remote.picture.replace(picture);
                    self.show_remote();
                }
                Ok(Some(Answer::Opened { way, address, port })) => {
                    self.remote.opened.borrow_mut().push((way, address, port));
                    self.show_remote();
                }
                Ok(Some(Answer::Failed { reason })) => {
                    self.remote.problem.replace(reason);
                    self.show_remote();
                }
                Ok(None) => break,
                Err(()) => {
                    self.remote.worker.replace(None);
                    self.forget_places();
                    self.show_remote();
                    return;
                }
            }
        }
        if self.remote.told.get().is_none_or(|told| told.elapsed() > Duration::from_millis(500)) {
            self.remote.told.set(Some(Instant::now()));
            let state = Order::State(self.remote_state());
            if let Some(worker) = &mut *self.remote.worker.borrow_mut() {
                worker.say(&state);
            }
        }
    }

    pub fn end_remote(&self) {
        drop(self.remote.worker.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_and_its_picture() {
        let code = new_code();
        assert!(code.len() == 6 && code.bytes().all(|digit| digit.is_ascii_digit()), "{code}");
        let picture = draw(&["10".into(), "01".into()]);
        assert_eq!(picture.size().width, 60);
        let pixels = picture.to_rgba8().unwrap();
        let at = |x: usize, y: usize| pixels.as_slice()[y * 60 + x].r;
        assert_eq!((at(0, 0), at(24, 24), at(30, 24), at(35, 35)), (255, 0, 255, 0));
    }
}
