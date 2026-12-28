//! The program and its desktop: media keys, orders from outside, the menu entry, and what to do when mpv is missing.
use super::App;
use crate::integrate::{self, IntegrationState};
use crate::media_keys::{Order, Playing};
use crate::picture;
use crate::player::State;
use crate::{MainWindow, SettingsWindow, Words};
use slint::ComponentHandle;
use std::rc::Rc;

impl App {
    /// What the media keys, the desktop or a second start ask for.
    pub fn take_orders(&self) {
        while let Ok(order) = self.orders.try_recv() {
            match order {
                Order::Play => self.resume(),
                Order::Pause => self.set_playing(false),
                Order::Toggle => self.toggle(),
                Order::Stop => {
                    self.end_watching();
                    self.player.stop();
                }
                Order::Next => self.go_next(false),
                Order::Previous => self.go_previous(),
                Order::Jump(seconds) => self.jump(seconds),
                Order::GoTo(seconds) => self.go_to(seconds),
                Order::Volume(volume) => self.set_volume(volume * 100.0),
                Order::Open(files) => {
                    self.open(files);
                    self.come_forward();
                }
                Order::Show => self.come_forward(),
                Order::Quit => {
                    let _ = slint::quit_event_loop();
                }
            }
        }
    }

    /// Plays, if it does not play already.
    pub fn resume(&self) {
        let state = self.player.state();
        if self.cast_state().is_some() {
            self.set_playing(true);
        } else if state.file.is_none() || state.paused || state.ended {
            self.player.toggle();
        }
    }

    pub fn come_forward(&self) {
        if let Some(window) = self.window.upgrade() {
            window.set_hidden_name(false);
            picture::come_forward(&window);
        }
    }

    /// Tells the desktop what is played.
    pub fn tell_desktop(&self, window: &MainWindow, state: &State) {
        let mut keys = self.media_keys.borrow_mut();
        let Some(keys) = &mut *keys else { return };
        let text = |name: &str| state.detail(name).to_string();
        let mut title = text("metadata/by-key/title");
        if title.is_empty() {
            title = state.title();
        }
        // After the boss key the media panel of the desktop does not tell it either.
        let hidden = window.get_hidden_name();
        keys.show(&Playing {
            loaded: state.file.is_some(),
            paused: state.paused || state.ended,
            title: if hidden { "ExoMotion".into() } else { title },
            artist: if hidden { String::new() } else { text("metadata/by-key/artist") },
            album: if hidden { String::new() } else { text("metadata/by-key/album") },
            duration: state.duration,
            position: state.position,
            volume: state.volume / 100.0,
            can_next: window.get_can_next(),
            can_previous: window.get_can_previous(),
        });
    }

    /// The part of the settings window about the menu entry.
    pub fn show_integration(&self, window: &SettingsWindow) {
        let state = integrate::state(&integrate::program_file());
        window.set_can_integrate(integrate::available());
        window.set_integrated(state == IntegrationState::Installed);
        window.set_integrated_elsewhere(match state {
            IntegrationState::OtherLocation(place) => place.to_string_lossy().into_owned().into(),
            _ => "".into(),
        });
    }

    pub fn connect_integration(self: &Rc<App>, window: &SettingsWindow) {
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_integrate(move |on| {
            let Some(window) = weak.upgrade() else { return };
            let icon = app.settings.borrow().icon_number();
            let done =
                if on { integrate::install(&integrate::program_file(), icon) } else { integrate::remove() };
            window.set_integration_error(done.err().map(|err| err.to_string()).unwrap_or_default().into());
            app.show_integration(&window);
        });
    }

    /// Another icon was chosen: the menu entry follows, if there is one for this program.
    pub fn new_icon_for_menu(&self) {
        let program = integrate::program_file();
        if integrate::state(&program) == IntegrationState::Installed {
            if let Err(err) = integrate::install(&program, self.settings.borrow().icon_number()) {
                eprintln!("exomotion: menu entry: {err}");
            }
        }
    }
}

/// There is no mpv: the window says so. Windows: it can be loaded; then the program starts anew.
pub fn without_mpv(window: &MainWindow, files: Vec<String>) {
    window.set_usable(false);
    window.set_only_video(false);
    window.set_message(window.global::<Words>().invoke_no_mpv(cfg!(windows)));
    #[cfg(windows)]
    offer_mpv(window, files);
    #[cfg(not(windows))]
    {
        window.set_can_load_mpv(true);
        window.set_mpv_of_system(true);
        window.on_load_mpv(move || {
            let files = files.clone();
            super::setup::offer(
                &[crate::setup::Thing::Mpv],
                super::setup::Reason::Playing,
                true,
                move || {
                    if std::process::Command::new(integrate::program_file()).args(&files).spawn().is_ok() {
                        let _ = slint::quit_event_loop();
                    }
                },
            );
        });
    }
}

#[cfg(windows)]
fn offer_mpv(window: &MainWindow, files: Vec<String>) {
    use std::sync::atomic::AtomicBool;
    window.set_can_load_mpv(true);
    let weak = window.as_weak();
    window.on_load_mpv(move || {
        let Some(window) = weak.upgrade() else { return };
        window.set_can_load_mpv(false);
        window.set_message(window.global::<Words>().invoke_loading_mpv(0));
        let (weak, files) = (weak.clone(), files.clone());
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(-1);
            let report = |share: f32| {
                let percent = (share * 100.0) as i32;
                if last.replace(percent) != percent {
                    let _ = weak.upgrade_in_event_loop(move |window| {
                        window.set_message(window.global::<Words>().invoke_loading_mpv(percent));
                    });
                }
            };
            let result = crate::load_mpv::load(&report, &AtomicBool::new(false));
            let _ = weak.upgrade_in_event_loop(move |window| match result {
                Ok(()) => {
                    let again = std::process::Command::new(integrate::program_file()).args(&files).spawn();
                    if again.is_ok() {
                        let _ = slint::quit_event_loop();
                    }
                }
                Err(err) => {
                    window.set_can_load_mpv(true);
                    window.set_message(window.global::<Words>().invoke_mpv_failed(err.into()));
                }
            });
        });
    });
}
