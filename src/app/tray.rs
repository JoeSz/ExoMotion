//! The icon beside the clock, and messages of the desktop when something happens while nobody looks at the window.
use super::App;
use crate::player::State;
use crate::{Act, AppIcons, Bar, ExoTrayIcon, MainWindow, Words};
use exocommon::tray::{Entry, Tray};
use slint::ComponentHandle;
use std::rc::Rc;

impl App {
    /// As the settings say.
    pub fn fit_tray(self: &Rc<App>) {
        let Some(window) = self.window.upgrade() else { return };
        let (settings, language) = (self.settings.borrow(), super::options::language(&window));
        let picture = window.global::<AppIcons>().invoke_at(settings.icon_number() as i32);
        let mut tray = self.tray.borrow_mut();
        let tray = tray.get_or_insert_with(|| {
            let app = self.clone();
            ExoTrayIcon::new("ExoMotion", &language, move |what| app.chosen_beside_clock(&what))
        });
        tray.language(&language);
        // (A desktop without a place for it.)
        if let Err(err) = tray.show(settings.tray, picture) {
            eprintln!("exomotion: the icon beside the clock: {err}");
        }
    }

    fn chosen_beside_clock(self: &Rc<App>, what: &Tray) {
        match what {
            Tray::Window => self.come_forward(),
            Tray::Quit => self.act(Act::Quit),
            Tray::Chosen(key) => match key.as_str() {
                "next" => self.act(Act::NextFile),
                "previous" => self.act(Act::PreviousFile),
                _ => self.toggle(),
            },
        }
    }

    /// Ten times a second.
    pub fn watch_tray(&self, window: &MainWindow, state: &State) {
        // After the boss key nobody reads there what was seen.
        let hidden = window.get_hidden_name();
        let title = if state.file.is_some() && !hidden { state.title() } else { String::new() };
        if let Some(tray) = &mut *self.tray.borrow_mut() {
            let (words, bar) = (window.global::<Words>(), window.global::<Bar>());
            let playing =
                if window.get_playing() { words.invoke_pause() } else { bar.invoke_name("play".into()) };
            // (Without a key it is only shown, not to be chosen.)
            let toggle = if self.player.is_usable() { "toggle" } else { "" };
            let next = if window.get_can_next() { "next" } else { "" };
            let previous = if window.get_can_previous() { "previous" } else { "" };
            tray.entries(vec![
                Entry::new(toggle, playing),
                Entry::new(next, bar.invoke_name("next".into())),
                Entry::new(previous, bar.invoke_name("previous".into())),
            ]);
            tray.now(&title);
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
