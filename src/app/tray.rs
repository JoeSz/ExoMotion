//! The icon beside the clock, and messages of the desktop when something happens while nobody looks at the window.
use super::App;
use crate::player::State;
use crate::{Act, AppIcons, MainWindow, Tray};
use slint::ComponentHandle;
use std::rc::Rc;

impl App {
    /// As the settings say.
    pub fn fit_tray(self: &Rc<App>) {
        let wanted = self.settings.borrow().tray;
        if !wanted {
            drop(self.tray.take());
            return;
        }
        if self.tray.borrow().is_none() {
            match Tray::new() {
                Ok(tray) => {
                    self.connect_tray(&tray);
                    self.tray.replace(Some(tray));
                }
                // (A desktop without a place for it.)
                Err(err) => return eprintln!("exomotion: the icon beside the clock: {err}"),
            }
        }
        if let (Some(tray), Some(window)) = (&*self.tray.borrow(), self.window.upgrade()) {
            tray.set_picture(
                window.global::<AppIcons>().invoke_at(self.settings.borrow().icon_number() as i32),
            );
        }
    }

    fn connect_tray(self: &Rc<App>, tray: &Tray) {
        let act = |what: Act| {
            let app = self.clone();
            move || app.act(what)
        };
        let app = self.clone();
        tray.on_toggle(move || app.toggle());
        tray.on_next(act(Act::NextFile));
        tray.on_previous(act(Act::PreviousFile));
        tray.on_quit(act(Act::Quit));
        let app = self.clone();
        tray.on_come(move || app.come_forward());
    }

    /// Ten times a second.
    pub fn watch_tray(&self, window: &MainWindow, state: &State) {
        // After the boss key nobody reads there what was seen.
        let hidden = window.get_hidden_name();
        let title = if state.file.is_some() && !hidden { state.title() } else { String::new() };
        if let Some(tray) = &*self.tray.borrow() {
            tray.set_now(title.as_str().into());
            tray.set_playing(window.get_playing());
            tray.set_loaded(window.get_loaded());
            tray.set_can_next(window.get_can_next());
            tray.set_can_previous(window.get_can_previous());
        }
        // Another file has begun: told when it came by itself, once its title is known.
        if state.opening || self.told_loads.get() == state.loads {
            return;
        }
        self.told_loads.set(state.loads);
        if self.by_itself.get() && !title.is_empty() {
            let artist = state.detail("metadata/by-key/artist");
            let song = state.detail("metadata/by-key/title");
            let title = if song.is_empty() { &title } else { song };
            self.notify(window, title, artist);
        }
    }

    /// Only when the window is not in front: there it is seen anyway.
    pub fn notify(&self, window: &MainWindow, title: &str, text: &str) {
        if !self.settings.borrow().notify
            || (window.get_active() && !window.window().is_minimized())
            || window.get_hidden_name()
        {
            return;
        }
        crate::notify::show(title, text, self.settings.borrow().icon_number(), window.window());
    }

    /// A video is saved or converted, or it has failed.
    pub fn notify_ready(&self, window: &MainWindow, text: &str) {
        self.notify(window, "ExoMotion", text);
    }
}
