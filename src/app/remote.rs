//! The remote control for phones (plugins/remote). It is off until the user switches it on in the settings.
use super::{options, App};
use crate::plugins::{Worker, REMOTE};
use crate::talk_remote::{Answer, Choice, Order, Pressed, State};
use crate::tracks::{Kind, Track};
use crate::{Act, SettingsTexts};
use exocommon::settings::Maker;
use exocommon::Value;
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

/// Dark points on a light ground with a light edge, as an SVG.
fn draw(rows: &[String]) -> String {
    const EDGE: usize = 4;
    let side = rows.len() + 2 * EDGE;
    let mut dots = String::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, dot)| *dot == b'1') {
            dots += &format!("M{} {}h1v1h-1z", x + EDGE, y + EDGE);
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {side}\" shape-rendering=\"crispEdges\"><path fill=\"#fff\" d=\"M0 0h{side}v{side}H0z\"/><path d=\"{dots}\"/></svg>"
    )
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
        self.show_options();
    }

    fn forget_places(&self) {
        self.remote.address.borrow_mut().clear();
        self.remote.picture.borrow_mut().clear();
        self.remote.opened.borrow_mut().clear();
    }

    /// Its part of the page of the plugin.
    pub fn list_remote(&self, mut page: Maker<'_>, t: &SettingsTexts) {
        let remote = self.settings.borrow().remote.clone();
        let (opened, problem) = (self.remote.opened.borrow(), self.remote.problem.borrow());
        let failed =
            if problem.is_empty() { String::new() } else { t.plugin_problem.replace("{}", &problem) };
        page = page.switch("remote-on", &*t.phones, "", remote.on);
        if !failed.is_empty() {
            page = page.note(failed).bad(true);
        }
        let code = if remote.code.is_empty() { &t.no_code } else { &t.code_what };
        page = page
            .text("code", &*t.code, &**code, "", &remote.code)
            .wide(110)
            .buttons(&[&t.new_code])
            .head(&*t.ways);
        let (ads, mpc) = (
            format!("Android: VlcFreemote, Wifi Remote Play. {}", t.only_ads),
            format!("Android: Wifi Remote Play. {}", t.mpc_what),
        );
        for (way, name, apps, on) in [
            (
                "kodi",
                "Kodi",
                "Android: Kore, Yatse. iPhone: Official Kodi Remote, SYBU for Kodi.",
                remote.ways.kodi,
            ),
            ("vlc", "VLC", &ads, remote.ways.vlc),
            ("mpd", "MPD (Music Player Daemon)", "Android: M.A.L.P. iPhone: MaximumMPD.", remote.ways.mpd),
            ("mpc", "MPC-HC", &mpc, remote.ways.mpc),
        ] {
            let place = opened.iter().find(|one| one.0 == way).map(|(_, address, port)| {
                format!("\n{}", t.address.replace("{0}", address).replace("{1}", &port.to_string()))
            });
            let what = format!("{apps}{}", place.unwrap_or_default());
            page = page.switch(&format!("way:{way}"), t.apps_for.replace("{}", name), what, on);
        }
        let address = self.remote.address.borrow();
        // (The page is not offered on Windows, the owner, 2026-12-27.)
        if !cfg!(windows) {
            let what = if address.is_empty() { String::new() } else { t.page_what.replace("{}", &address) };
            page = page.switch("way:page", &*t.page, what, remote.ways.page);
        }
        let picture = self.remote.picture.borrow();
        if !address.is_empty() && !picture.is_empty() {
            page = page.picture("remote-picture", &draw(&picture), (190, 190));
        }
        page.note(&*t.kde);
    }

    /// One of its lines was changed. False: it is not one of them.
    pub fn change_remote(&self, key: &str, value: &Value) -> bool {
        {
            let mut settings = App::remote_settings(self);
            match key {
                "remote-on" => settings.on = value.is_on(),
                "code" => settings.code = value.text().trim().chars().take(40).collect(),
                "way:page" => settings.ways.page = value.is_on(),
                "way:kodi" => settings.ways.kodi = value.is_on(),
                "way:vlc" => settings.ways.vlc = value.is_on(),
                "way:mpd" => settings.ways.mpd = value.is_on(),
                "way:mpc" => settings.ways.mpc = value.is_on(),
                _ => return false,
            }
            // Without a code only when that was wanted: the first time there is always one.
            if settings.on && settings.code.is_empty() && !settings.known {
                settings.code = new_code();
            }
            settings.known |= settings.on;
        }
        self.settings.borrow().save();
        self.fit_remote();
        true
    }

    pub fn new_remote_code(&self) {
        App::remote_settings(self).code = new_code();
        self.settings.borrow().save();
        self.fit_remote();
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
            Pressed::Toggle => self.toggle(),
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
                    self.show_options();
                }
                Ok(Some(Answer::Opened { way, address, port })) => {
                    self.remote.opened.borrow_mut().push((way, address, port));
                    self.show_options();
                }
                Ok(Some(Answer::Failed { reason })) => {
                    self.remote.problem.replace(reason);
                    self.show_options();
                }
                Ok(None) => break,
                Err(()) => {
                    self.remote.worker.replace(None);
                    self.forget_places();
                    self.show_options();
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
        assert!(
            picture.contains("viewBox=\"0 0 10 10\"") && picture.contains("d=\"M4 4h1v1h-1zM5 5h1v1h-1z\""),
            "{picture}"
        );
        assert!(slint::Image::load_from_svg_data(picture.as_bytes()).is_ok());
    }
}
