//! The icon beside the clock, and messages of the desktop when something happens while nobody looks at the window.
use super::App;
use crate::player::State;
use crate::{Act, AppIcons, Bar, ExoTrayIcon, MainWindow, Words};
use exocommon::tray::{Entry, Tray};
use slint::ComponentHandle;
use std::rc::Rc;
use std::time::{Duration, Instant};

impl App {
    /// As the settings say.
    pub fn fit_tray(self: &Rc<App>) {
        let Some(window) = self.window.upgrade() else { return };
        let (settings, language) = (self.settings.borrow(), super::options::language(&window));
        let coloured = super::options::PICTURES[settings.icon_number()];
        // (The place beside the clock can have other colours than the windows.)
        let dark = exocommon::tray::on_dark(super::skins::system_is_dark());
        self.tray_dark.set((dark, Instant::now()));
        let drawn = exocommon::tray::dressed(&settings.tray_look, dark, exocommon::tray::MOTION, coloured);
        let picture = slint::Image::load_from_svg_data(drawn.as_bytes())
            .unwrap_or_else(|_| window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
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
                _ => {
                    // (A video wants to be seen.)
                    if self.away.get() && !self.plays_without_window() {
                        self.come_forward();
                    }
                    self.toggle();
                }
            },
        }
    }

    /// Music, or something that another device shows.
    fn plays_without_window(&self) -> bool {
        self.player.state().is_music() || self.cast_state().is_some()
    }

    /// The window is being closed. `true`: the program stays, as an icon beside the clock. A video waits then, music goes on, and so does what is being
    /// recorded, converted or shown on another device.
    pub fn goes_beside_clock(&self) -> bool {
        let wanted = {
            let settings = self.settings.borrow();
            settings.tray && settings.tray_stays
        };
        let there = self.tray.borrow().as_ref().is_some_and(ExoTrayIcon::is_shown);
        // (Without a place for icons nobody could find it again.)
        let Some(window) = self.window.upgrade().filter(|_| wanted && there && exocommon::tray::place())
        else {
            return false;
        };
        if !self.plays_without_window() {
            self.set_playing(false);
        }
        super::fill_monitor(&window, false);
        self.finish_options();
        if let Some(options) = &*self.options.borrow() {
            let _ = options.window.hide();
        }
        // (The computer may be switched off while it is only an icon.)
        self.save_watching();
        self.save_settings(&window);
        self.away.set(true);
        true
    }

    /// With what belongs to the window and not to the settings.
    pub fn save_settings(&self, window: &MainWindow) {
        let mut settings = self.settings.borrow().clone();
        // (Without mpv the window began with its bars, whatever the settings say.)
        if self.player.is_usable() {
            settings.only_video = window.get_only_video();
        }
        settings.list_open = window.get_list_open();
        settings.volume = self.player.state().volume;
        settings.save();
    }

    /// The user can change the colours of the taskbar at any time, and nobody tells it.
    pub fn watch_taskbar(self: &Rc<App>) {
        let (dark, asked) = self.tray_dark.get();
        let follows = {
            let settings = self.settings.borrow();
            settings.tray && !matches!(settings.tray_look.as_str(), "light" | "dark" | "colour")
        };
        if !follows || asked.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.tray_dark.set((dark, Instant::now()));
        if exocommon::tray::on_dark(super::skins::system_is_dark()) != dark {
            self.fit_tray();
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
            || (window.get_active() && !window.window().is_minimized() && !self.away.get())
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
