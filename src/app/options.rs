//! The settings window, and making the settings count.
use super::App;
use crate::decoder::{self, AUTOMATIC, PROCESSOR, WAYS};
use crate::hdr::OUTPUTS;
use crate::keys::{shown, Keys, COMMANDS};
use crate::settings::{Settings, ICONS, LANGUAGES, SUBTITLE_SITE};
use crate::sound::EVENLY;
use crate::toolbar::LAYOUTS;
use crate::{AppIcons, KeyRow, MainWindow, SettingsWindow, Words};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

/// The numbers of the pages in ui/settings.slint; those of the plugins follow from 100 on.
pub const PLUGINS_PAGE: i32 = 5;

/// The two letters of the language that the window is shown in.
pub fn language(window: &MainWindow) -> String {
    window.global::<Words>().invoke_language().into()
}

/// Before anything is written: the language and the colours.
pub fn use_language_and_colours(window: &MainWindow, settings: &Settings) {
    let system = sys_locale::get_locale().unwrap_or_default();
    let code = if settings.language.is_empty() { system.as_str() } else { &settings.language };
    let code = code.split(['-', '_', '.']).next().unwrap_or_default();
    // (English is the language of the texts themselves.)
    let code = if LANGUAGES.contains(&code) { code } else { "en" };
    if let Err(err) = slint::select_bundled_translation(if code == "en" { "" } else { code }) {
        eprintln!("exomotion: language {code}: {err}");
    }
    super::skins::put_on(window, settings);
    window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
}

impl App {
    /// The page "Buttons" with the list of the icon bar.
    pub fn choose_icons(self: &Rc<App>) {
        self.show_settings_page(8);
        if let Some(window) = &*self.options.borrow() {
            window.set_bar_which(1);
            self.fill_bar(window);
        }
    }

    pub fn show_settings_page(self: &Rc<App>, page: i32) {
        self.show_settings();
        if let Some(window) = &*self.options.borrow() {
            window.set_page(page);
        }
    }

    pub fn show_settings(self: &Rc<App>) {
        if self.options.borrow().is_none() {
            match SettingsWindow::new() {
                Ok(window) => {
                    self.connect_settings(&window);
                    self.fill_settings(&window);
                    self.options.replace(Some(window));
                }
                Err(err) => eprintln!("exomotion: settings window: {err}"),
            }
        }
        if let Some(window) = &*self.options.borrow() {
            let _ = window.show();
        }
        self.show_remote();
        self.look_at_status();
        self.show_plugins();
    }

    fn fill_settings(&self, window: &SettingsWindow) {
        let settings = self.settings.borrow();
        let language = LANGUAGES.iter().position(|code| *code == settings.language).map_or(0, |at| at + 1);
        window.set_language(language as i32);
        window.set_appearance(settings.appearance);
        window.set_icon_number(settings.icon_number() as i32);
        window.set_layout(crate::toolbar::layout(&settings.layout) as i32);
        // (Every window has colours of its own.)
        super::skins::dress(window);
        window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
        window.set_with_folder(settings.with_folder);
        window.set_show_menu(settings.menu_bar);
        window.set_show_icons(settings.icon_bar);
        window.set_subtitles(settings.subtitles as i32);
        window.set_passthrough(settings.passthrough);
        window.set_encode(settings.encode);
        window.set_one_window(settings.one_window);
        window.set_tray(settings.tray);
        window.set_notify(settings.notify);
        window.set_evenly(EVENLY.iter().position(|one| *one == settings.evenly).unwrap_or(0) as i32);
        window.set_subtitle_site(settings.subtitle_site.as_str().into());
        let ways = decoder::ways();
        let mut names = vec![window.invoke_decoder_automatic()];
        names.extend(
            ways.iter()
                .filter_map(|way| WAYS.iter().find(|(id, _)| id == way))
                .map(|(_, name)| (*name).into()),
        );
        names.push(window.invoke_decoder_processor());
        let last = names.len() - 1;
        window.set_decoder_names(ModelRc::new(VecModel::from(names)));
        window.set_decoder(match settings.decoder.as_str() {
            PROCESSOR => last,
            chosen => ways.iter().position(|way| *way == chosen).map_or(0, |at| at + 1),
        } as i32);
        let state = self.player.state();
        window.set_decoder_now(match state.detail("hwdec-current") {
            "" => SharedString::new(),
            "no" => window.invoke_decoder_processor(),
            now => now.into(),
        });
        window.set_draw_by_processor(settings.draw_by_processor);
        window.set_can_draw_by_processor(cfg!(target_os = "linux"));
        window.set_hdr_output(OUTPUTS.iter().position(|one| *one == settings.hdr_output).unwrap_or(0) as i32);
        window.set_go_on(settings.go_on as i32);
        drop(settings);
        self.show_integration(window);
        self.fill_keys(window);
        self.fill_skins(window);
        self.fill_bar(window);
    }

    fn fill_keys(&self, window: &SettingsWindow) {
        let Some(main) = self.window.upgrade() else { return };
        let (language, words, keys) = (language(&main), main.global::<Words>(), self.keys.borrow());
        let row = |id: &str| KeyRow {
            id: id.into(),
            name: words.invoke_command(id.into()),
            keys: written(&keys, id, &language).into(),
        };
        let rows: Vec<KeyRow> = COMMANDS.iter().map(|command| row(command.id)).collect();
        window.set_keys(ModelRc::new(VecModel::from(rows)));
    }

    fn connect_settings(self: &Rc<App>, window: &SettingsWindow) {
        self.connect_integration(window);
        self.connect_status(window);
        self.connect_plugins(window);
        self.connect_skins(window);
        self.connect_bar(window);
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_usual_site(move || {
            if let Some(window) = weak.upgrade() {
                window.set_subtitle_site(SUBTITLE_SITE.into());
                app.take_settings(&window);
            }
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_changed_something(move || {
            if let Some(window) = weak.upgrade() {
                app.take_settings(&window);
            }
        });
        let app = self.clone();
        window.on_forget_all(move || app.forget(true));
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_new_key(move |id, text, control, shift, alt| {
            let Some(key) = crate::keys::name(&text, control, shift, alt) else { return false };
            app.keys.borrow_mut().set(&id, Some(&key));
            app.keys_changed(&weak);
            true
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_remove_key(move |id| {
            app.keys.borrow_mut().set(&id, None);
            app.keys_changed(&weak);
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_reset_keys(move || {
            app.keys.borrow_mut().reset();
            app.keys_changed(&weak);
        });
        let weak = window.as_weak();
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                window.set_waiting("".into());
                let _ = window.hide();
            }
        });
    }

    fn keys_changed(&self, window: &slint::Weak<SettingsWindow>) {
        self.settings.borrow_mut().keys = self.keys.borrow().changed().clone();
        self.settings.borrow().save();
        self.show_keys();
        if let Some(window) = window.upgrade() {
            self.fill_keys(&window);
        }
    }

    /// The menus ask for their keys again.
    pub fn show_keys(&self) {
        if let Some(window) = self.window.upgrade() {
            let keys = window.global::<crate::Keys>();
            keys.set_version(keys.get_version() + 1);
        }
    }

    /// Something was changed in the window: it counts at once.
    fn take_settings(self: &Rc<App>, window: &SettingsWindow) {
        let Some(main) = self.window.upgrade() else { return };
        let before = self.settings.borrow().clone();
        let mut new = before.clone();
        new.language = match window.get_language() {
            0 => String::new(),
            at => LANGUAGES.get(at as usize - 1).copied().unwrap_or_default().into(),
        };
        new.appearance = window.get_appearance();
        new.icon = ICONS[(window.get_icon_number() as usize).min(ICONS.len() - 1)].into();
        new.layout = LAYOUTS.get(window.get_layout() as usize).copied().unwrap_or_default().into();
        new.with_folder = window.get_with_folder();
        (new.menu_bar, new.icon_bar) = (window.get_show_menu(), window.get_show_icons());
        new.subtitles = window.get_subtitles().into();
        new.passthrough = window.get_passthrough();
        new.encode = window.get_encode();
        new.one_window = window.get_one_window();
        (new.tray, new.notify) = (window.get_tray(), window.get_notify());
        new.evenly = EVENLY.get(window.get_evenly() as usize).copied().unwrap_or_default();
        new.subtitle_site = window.get_subtitle_site().trim().into();
        let ways = decoder::ways();
        new.decoder = match window.get_decoder() as usize {
            0 => AUTOMATIC,
            at => ways.get(at - 1).copied().unwrap_or(PROCESSOR),
        }
        .into();
        new.draw_by_processor = window.get_draw_by_processor();
        new.hdr_output = OUTPUTS.get(window.get_hdr_output() as usize).copied().unwrap_or_default();
        new.go_on = window.get_go_on().into();
        self.settings.replace(new.clone());
        new.save();
        main.set_with_folder(new.with_folder);
        main.set_passthrough(new.passthrough);
        main.set_encode(new.encode);
        if new.passthrough != before.passthrough {
            self.player.set_passthrough(new.passthrough);
        }
        if new.decoder != before.decoder {
            self.show_look();
        }
        if (new.menu_bar, new.icon_bar, &new.layout) != (before.menu_bar, before.icon_bar, &before.layout) {
            self.fit_bar(&main);
        }
        if new.evenly != before.evenly {
            self.player.set_evenly(new.evenly);
        }
        if (new.tray, &new.icon) != (before.tray, &before.icon) {
            self.fit_tray();
        }
        if new.encode != before.encode {
            self.player.set_encode(new.encode);
        }
        if (&new.language, new.appearance, &new.icon) != (&before.language, before.appearance, &before.icon) {
            use_language_and_colours(&main, &new);
            self.dress_all();
            self.fill_skins(window);
            window.set_app_icon(main.get_app_icon());
            self.show_keys();
            self.fill_keys(window);
            self.new_icon_for_menu();
        }
        self.player.set_subtitle_rule(new.subtitles, language(&main));
    }
}

/// "Ctrl+O", "F, F11"
fn written(keys: &Keys, id: &str, language: &str) -> String {
    keys.of(id).iter().map(|key| shown(key, language)).collect::<Vec<_>>().join(", ")
}

/// Behind the title in a menu: the first key is enough there.
pub fn in_menu(keys: &Keys, id: &str, language: &str) -> String {
    keys.of(id).first().map(|key| format!("  ({})", shown(key, language))).unwrap_or_default()
}
