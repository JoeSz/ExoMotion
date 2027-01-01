//! The settings: what can be set, page by page, and what happens then. The window itself is that of all Exo programs (exocommon), and only shows this list.
use super::panels::color;
use super::{skins, App};
use crate::decoder::{self, AUTOMATIC, PROCESSOR, WAYS};
use crate::hdr::OUTPUTS;
use crate::integrate::{self, IntegrationState};
use crate::keys::{shown, Keys, COMMANDS};
use crate::settings::{ControlsLook, CounterLook, Settings, ICONS, LANGUAGES, SUBTITLE_SITE};
use crate::sound::EVENLY;
use crate::subtitles::SubtitleLook;
use crate::toolbar::{self, Row, LAYOUTS};
use crate::{
    AppIcons, Bar, ControlsValues, Counters, ExoSettings, MainWindow, SettingsTexts, SettingsWindow,
    SettingsWords, Words,
};
use exocommon::{Entry, Event, Heard, Kind, Looks, Value};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The settings window, once it was opened.
pub struct Options {
    pub window: SettingsWindow,
    pub all: ExoSettings,
    looks: RefCell<Looks>,
    /// Whose buttons are shown: 0 those that play, 1 the icon bar.
    which: Cell<usize>,
    integration_error: RefCell<String>,
    /// What the page "Storage" remembers.
    pub storage: RefCell<exocommon::storage::StoragePage>,
}

/// The SVGs of `ICONS`.
pub const PICTURES: [&str; ICONS.len()] = [
    include_str!("../../ui/icons/app/viewfinder-record.svg"),
    include_str!("../../ui/icons/app/viewfinder-record-green.svg"),
    include_str!("../../ui/icons/app/viewfinder-record-dark.svg"),
    include_str!("../../ui/icons/app/viewfinder-play.svg"),
    include_str!("../../ui/icons/app/motion-trail.svg"),
    include_str!("../../ui/icons/app/speed-lines.svg"),
    include_str!("../../ui/icons/app/film-play.svg"),
    include_str!("../../ui/icons/app/ring-record.svg"),
];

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
    skins::put_on(window, settings);
    window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
}

/// Where this one is in a list; 0 if it is not there.
fn place<T: PartialEq>(all: &[T], one: &T) -> usize {
    all.iter().position(|other| other == one).unwrap_or(0)
}

/// The buttons for the list that can be sorted, and back: its lines have another name there.
fn for_window(rows: Vec<Row>) -> Vec<(String, bool)> {
    let id = |id: String| if id == toolbar::LINE { Entry::LINE.into() } else { id };
    rows.into_iter().map(|row| (id(row.id), row.shown)).collect()
}

fn from_window(rows: &[(String, bool)]) -> Vec<Row> {
    let id = |id: &str| if id == Entry::LINE { toolbar::LINE.into() } else { id.into() };
    rows.iter().map(|(own, shown)| Row { id: id(own), shown: *shown }).collect()
}

impl App {
    /// The page "Buttons" with the list of the icon bar.
    pub fn choose_icons(self: &Rc<App>) {
        self.make_options();
        if let Some(options) = &*self.options.borrow() {
            options.which.set(1);
        }
        self.show_settings_page("buttons");
    }

    pub fn show_settings_page(self: &Rc<App>, page: &str) {
        self.show_settings();
        if let Some(options) = &*self.options.borrow() {
            options.all.edit(|all| all.open(page));
        }
    }

    pub fn show_settings(self: &Rc<App>) {
        self.make_options();
        if let Some(options) = &*self.options.borrow() {
            // (There may be other files now.)
            options.looks.borrow_mut().look_again();
        }
        // (Looks for them again, and lists everything.)
        self.show_plugins();
        self.look_at_status();
        if let Some(options) = &*self.options.borrow() {
            if let Err(err) = options.all.show() {
                eprintln!("exomotion: settings window: {err}");
            }
        }
    }

    fn make_options(self: &Rc<App>) {
        let Some(main) = self.window.upgrade().filter(|_| self.options.borrow().is_none()) else { return };
        match SettingsWindow::new() {
            Ok(window) => {
                let texts = main.global::<SettingsWords>().get_texts();
                let app = self.clone();
                let settings = exocommon::Settings::new(&language(&main));
                let all = ExoSettings::new(&window, settings, move |_, event| app.heard(&event));
                let app = self.clone();
                window.on_layout_chosen(move |number| app.choose_layout(number));
                let looks = RefCell::new(skins::looks(&main, &self.settings.borrow(), &texts));
                let (which, integration_error) = (Cell::default(), RefCell::default());
                let storage = RefCell::default();
                self.options.replace(Some(Options { window, all, looks, which, integration_error, storage }));
            }
            Err(err) => eprintln!("exomotion: settings window: {err}"),
        }
    }

    /// The program ends: what stands in a field that was not left yet counts, too.
    pub fn finish_options(&self) {
        if let Some(options) = &*self.options.borrow() {
            options.all.finish();
        }
    }

    /// Lists everything anew, if the window is there: something is different. (It only touches what is.)
    pub fn show_options(&self) {
        let options = self.options.borrow();
        let (Some(options), Some(main)) = (&*options, self.window.upgrade()) else { return };
        skins::dress(&options.window);
        options.window.set_app_icon(main.get_app_icon());
        let texts = main.global::<SettingsWords>().get_texts();
        let settings = self.settings.borrow();
        options.window.set_layout(toolbar::layout(&settings.layout) as i32);
        let mut looks = options.looks.borrow_mut();
        skins::fit(&mut looks, &main, &settings, &texts);
        let language = language(&main);
        // (The page that is open stays, also that of a plugin that was just switched off.)
        let page = options.all.read(|all| all.page_key().to_string());
        options.all.edit(|all| {
            all.language = exocommon::words::language(&language);
            all.again(|all| self.list(all, &main, options, &looks, &settings, &texts, &page));
            looks.fill(all, &language, skins::system_is_dark());
        });
        options.all.dress(&skins::now());
        options.all.letters(settings.letters);
    }

    /// While a colour is being mixed: only what everything is painted with.
    fn show_colours(&self) {
        let options = self.options.borrow();
        let (Some(options), Some(main)) = (&*options, self.window.upgrade()) else { return };
        options.all.edit(|all| options.looks.borrow().fill(all, &language(&main), skins::system_is_dark()));
        options.all.dress(&skins::now());
    }

    /// Everything that can be set. The key of a line is the name in the settings file, where it has one there. (Not "icons": exocommon has a line of its own for
    /// the icons of the skins.)
    #[allow(clippy::too_many_arguments)]
    fn list(
        &self,
        all: &mut exocommon::Settings,
        main: &MainWindow,
        options: &Options,
        looks: &Looks,
        now: &Settings,
        t: &SettingsTexts,
        open: &str,
    ) {
        let skin = looks.icons_from();
        let icon = |name: &str| skins::page_icon(skin, name);
        let tongue = all.language;
        skins::with_icon(all.common("general"), skin, "page-general")
            .tray(tongue, now.tray, Some(now.tray_stays))
            .tray_look(tongue, &now.tray_look, now.tray)
            .switch(
                "one_window",
                &*t.one_window,
                if now.tray { &*t.one_with_icon } else { &*t.next_start },
                now.is_alone(),
            )
            .enabled(!now.tray)
            .switch("notify", &*t.notify, &*t.not_in_front, now.notify)
            .letters(tongue, now.letters);
        if let Some(line) = all.line_mut("tray-stays") {
            line.usual = Some(Value::On(Settings::default().tray_stays));
        }
        // (Its second sentence is about a desktop of Linux.)
        if let Some(line) = all.line_mut("tray").filter(|_| cfg!(windows)) {
            if let Some((first, _)) = line.what.split_once(". ") {
                line.what = format!("{first}.");
            }
        }

        let languages = [&*t.as_system, "Magyar", "Deutsch", "English"];
        let language = LANGUAGES.iter().position(|code| *code == now.language).map_or(0, |at| at + 1);
        let names: Vec<String> = (1..=ICONS.len()).map(|number| format!("{} {number}", t.app_icon)).collect();
        let icons: Vec<(&str, &str)> = names.iter().map(String::as_str).zip(PICTURES).collect();
        let words = main.global::<SettingsWords>();
        let layouts: Vec<_> =
            (0..LAYOUTS.len() as i32).map(|number| words.invoke_layout_name(number)).collect();
        let layouts: Vec<&str> =
            std::iter::once(&*t.layout).chain(layouts.iter().map(|name| &**name)).collect();
        let page = all.appearance(looks.scheme, &languages, language, looks.place());
        skins::with_icon(page, skin, "page-look")
            .before("skins")
            .pictures("icon", &*t.app_icon, "", &icons, 34, now.icon_number())
            .own("layouts")
            .also(&layouts)
            .go("buttons", &*t.choose_buttons, "");

        self.list_system(all, options, looks, t);
        self.list_storage(all, skins::own_icon(skin, "page-storage"), t);
        self.list_buttons(all, main, options, looks, now, t);

        let words = main.global::<Words>();
        let keys = self.keys.borrow();
        let mut page = all
            .page("keys", &*t.keys, &icon("page-keys"))
            .add(Kind::Head, "keys-usual", &*t.keys, "", Value::None)
            .buttons(&[&t.keys_usual])
            .note(&*t.keys_note);
        for command in &COMMANDS {
            let name = words.invoke_command(command.id.into());
            page = page.keys(&format!("key:{}", command.id), &*name, "", &keys.of(command.id).join(", "));
        }

        let go_on = [&t.go_on_ask, &t.go_on_there, &t.go_on_never];
        let evenly = [&t.evenly_no, &t.evenly_songs, &t.evenly_albums];
        all.page("playback", &*t.playback, &icon("page-playback"))
            .switch("with_folder", &*t.with_folder, "", now.with_folder)
            .list("go_on", &*t.go_on, "", &go_on, now.go_on as usize)
            .button("forget", &*t.forget_all, &*t.forget_what, &t.forget)
            .list("evenly", &*t.evenly, "", &evenly, place(&EVENLY, &now.evenly))
            .head(&*t.amplifier)
            .note(&*t.amplifier_what)
            .switch("passthrough", &*t.passthrough, "", now.passthrough)
            .switch("encode", &*t.encode, "", now.encode);

        self.list_subtitles(all, &icon("page-subtitles"), main, now, t);

        let ways = decoder::ways();
        let known = ways.iter().filter_map(|way| WAYS.iter().find(|(id, _)| id == way));
        let mut decoders: Vec<&str> = vec![&t.automatic];
        decoders.extend(known.map(|(_, name)| *name));
        decoders.push(&t.processor);
        let decoder = match now.decoder.as_str() {
            PROCESSOR => decoders.len() - 1,
            chosen => ways.iter().position(|way| *way == chosen).map_or(0, |at| at + 1),
        };
        let what = match self.player.state().detail("hwdec-current") {
            "" => t.decoder_what.to_string(),
            "no" => t.decoder_now.replace("{}", &t.processor),
            now => t.decoder_now.replace("{}", now),
        };
        let mut page = all.page("video", &*t.video, &icon("page-video")).list(
            "decoder",
            &*t.decoder,
            what,
            &decoders,
            decoder,
        );
        if cfg!(target_os = "linux") {
            page = page.switch("draw_by_processor", &*t.draw, &*t.draw_what, now.draw_by_processor);
        }
        let outputs = [&t.hdr_automatic, &t.hdr_always, &t.hdr_never];
        page.list("hdr_output", &*t.hdr, &*t.hdr_what, &outputs, place(&OUTPUTS, &now.hdr_output));

        self.list_plugins(all, main, looks, t, open);
        self.list_status(skins::with_icon(all.common("status").group(), skin, "page-status"), t);
    }

    /// The same as the panel beside the video (ui/panels.slint), and what else there is about subtitles.
    fn list_subtitles(
        &self,
        all: &mut exocommon::Settings,
        icon: &str,
        main: &MainWindow,
        now: &Settings,
        t: &SettingsTexts,
    ) {
        let look = &now.subtitle_look;
        let begins = [&t.subtitles_beside, &t.subtitles_marked, &t.never];
        // (Until the fonts are known there is only the one that is chosen: `offer_fonts` lists them again.)
        self.offer_fonts(main);
        let (fonts, font) = (main.get_fonts(), main.get_font_at());
        let fonts: Vec<String> = slint::Model::iter(&fonts).map(String::from).collect();
        let usual = SubtitleLook::default();
        all.page("subtitle-page", &*t.subtitle_page, icon)
            .list("subtitles", &*t.subtitles, "", &begins, now.subtitles as usize)
            .text("subtitle_site", &*t.site, &*t.site_what, "", &now.subtitle_site)
            .full()
            .usual(SUBTITLE_SITE)
            .head(&*t.subtitle_look)
            .button("subtitle_look", &*t.beside_video, &*t.beside_video_what, &t.open)
            .list("sub:font", &*t.font, "", &fonts, font.max(0) as usize)
            .shown(!fonts.is_empty())
            .slider("sub:size", &*t.size, "", 40..=250, look.size)
            .unit("%")
            .usual(usual.size)
            .slider("sub:place", &*t.place, &*t.place_what, 0..=100, look.place)
            .usual(usual.place)
            .slider("sub:line", &*t.line_height, "", 60..=200, look.line_height)
            .unit("%")
            .usual(usual.line_height)
            .slider("sub:outline", &*t.outline, "", 0..=60, look.outline)
            .usual(usual.outline)
            .color("sub:color", &*t.color, "", &look.color().to_lowercase())
            .switch("sub:bold", &*t.bold, "", look.bold)
            .switch("sub:italic", &*t.italic, "", look.italic)
            .head(&*t.shadow)
            .switch("sub:shadow", &*t.with_shadow, "", look.shadow)
            .color("sub:shadow-color", &*t.color, "", &look.shadow_color)
            .enabled(look.shadow)
            .slider("sub:shadow-opacity", &*t.opacity, "", 0..=100, look.shadow_opacity)
            .unit("%")
            .enabled(look.shadow)
            .slider("sub:shadow-size", &*t.distance, "", 0..=80, look.shadow_size)
            .enabled(look.shadow)
            .head(&*t.box_behind)
            .switch("sub:box", &*t.on_box, "", look.on_box)
            .color("sub:box-color", &*t.color, "", &look.box_color)
            .enabled(look.on_box)
            .slider("sub:box-opacity", &*t.opacity, "", 0..=100, look.box_opacity)
            .unit("%")
            .enabled(look.on_box)
            .slider("sub:box-round", &*t.rounding, "", 0..=40, look.box_round)
            .enabled(look.on_box)
            .button("sub-usual", &*t.subtitle_look, &*t.look_note, &t.as_usual);
    }

    fn change_subtitle_look(self: &Rc<App>, part: &str, value: &Value) {
        let Some(main) = self.window.upgrade() else { return };
        let mut look = self.settings.borrow().subtitle_look.clone();
        match part {
            "font" => {
                let name = slint::Model::row_data(&main.get_fonts(), value.at()).filter(|_| value.at() > 0);
                look.font = name.unwrap_or_default().into();
            }
            "size" => look.size = value.number(),
            "place" => look.place = value.number(),
            "line" => look.line_height = value.number(),
            "outline" => look.outline = value.number(),
            "color" => look.take_color(value.text()),
            "bold" => look.bold = value.is_on(),
            "italic" => look.italic = value.is_on(),
            "shadow" => look.shadow = value.is_on(),
            "shadow-color" => look.shadow_color = value.text().into(),
            "shadow-opacity" => look.shadow_opacity = value.number(),
            "shadow-size" => look.shadow_size = value.number(),
            "box" => look.on_box = value.is_on(),
            "box-color" => look.box_color = value.text().into(),
            "box-opacity" => look.box_opacity = value.number(),
            "box-round" => look.box_round = value.number(),
            _ => return,
        }
        self.use_subtitle_look(look);
        self.show_subtitle_look(&main);
        if part == "font" {
            self.offer_fonts(&main);
        }
        self.enable_subtitle_lines();
    }

    fn enable_subtitle_lines(&self) {
        let Some(options) = &*self.options.borrow() else { return };
        let (shadow, on_box) = {
            let settings = self.settings.borrow();
            (settings.subtitle_look.shadow, settings.subtitle_look.on_box)
        };
        options.all.edit(|all| {
            for (on, lines) in [
                (shadow, ["sub:shadow-color", "sub:shadow-opacity", "sub:shadow-size"]),
                (on_box, ["sub:box-color", "sub:box-opacity", "sub:box-round"]),
            ] {
                lines.iter().for_each(|line| all.enable(line, on));
            }
        });
    }

    /// Something was changed in the panel or in the menu: the page follows.
    pub fn tell_subtitle_page(&self) {
        if let Some(options) = &*self.options.borrow() {
            let look = self.settings.borrow().subtitle_look.clone();
            let font = self.window.upgrade().map_or(0, |main| main.get_font_at().max(0) as usize);
            options.all.edit(|all| {
                for (key, number) in [
                    ("sub:size", look.size),
                    ("sub:place", look.place),
                    ("sub:line", look.line_height),
                    ("sub:outline", look.outline),
                    ("sub:shadow-opacity", look.shadow_opacity),
                    ("sub:shadow-size", look.shadow_size),
                    ("sub:box-opacity", look.box_opacity),
                    ("sub:box-round", look.box_round),
                ] {
                    all.set(key, number);
                }
                for (key, color) in [
                    ("sub:color", look.color().to_lowercase()),
                    ("sub:shadow-color", look.shadow_color),
                    ("sub:box-color", look.box_color),
                ] {
                    all.set(key, color.as_str());
                }
                for (key, on) in [
                    ("sub:bold", look.bold),
                    ("sub:italic", look.italic),
                    ("sub:shadow", look.shadow),
                    ("sub:box", look.on_box),
                ] {
                    all.set(key, on);
                }
                all.set("sub:font", Value::At(font));
            });
        }
        self.enable_subtitle_lines();
    }

    fn list_system(
        &self,
        all: &mut exocommon::Settings,
        options: &Options,
        looks: &Looks,
        t: &SettingsTexts,
    ) {
        let mut page = skins::with_icon(all.common("system"), looks.icons_from(), "page-system");
        if integrate::available() {
            let (what, buttons) = match integrate::state(&integrate::program_file()) {
                IntegrationState::Installed => (t.menu_there.to_string(), vec![&*t.menu_take]),
                IntegrationState::OtherLocation(place) => (
                    t.menu_elsewhere.replace("{}", &place.to_string_lossy()),
                    vec![&*t.menu_put, &*t.menu_take],
                ),
                IntegrationState::NotInstalled => (t.menu_not.to_string(), vec![&*t.menu_put]),
            };
            page = page.add(Kind::Buttons, "menu", &*t.menu, what, Value::None).buttons(&buttons);
        }
        let error = options.integration_error.borrow();
        if !error.is_empty() {
            page.note(&**error).bad(true);
        }
    }

    fn list_buttons(
        &self,
        all: &mut exocommon::Settings,
        main: &MainWindow,
        options: &Options,
        looks: &Looks,
        now: &Settings,
        t: &SettingsTexts,
    ) {
        let bar = main.global::<Bar>();
        let entries: Vec<Entry> = toolbar::rows(&[])
            .into_iter()
            .map(|row| {
                let (icon, coloured) = skins::button_icon(looks.icons_from(), &row.id);
                let name = bar.invoke_name(row.id.as_str().into()).to_string();
                Entry { coloured, ..Entry::new(&row.id, name, &icon) }
            })
            .collect();
        let rows = |saved: &[String], usual| for_window(toolbar::rows(&toolbar::chosen(saved, usual)));
        let (playing, icons) = (rows(&now.bar, toolbar::CONTROLS), rows(&now.icons, toolbar::ICON_BAR));
        let which = options.which.get();
        all.page("buttons", &*t.buttons, &skins::page_icon(looks.icons_from(), "page-toolbar"))
            .group()
            .switch("menu_bar", &*t.show_menu, "", now.menu_bar)
            .switch("icon_bar", &*t.show_icons, "", now.icon_bar)
            .list("which", &*t.buttons, &*t.buttons_what, &[&t.buttons_play, &t.buttons_icons], which)
            .order("bar-playing", "", "", &entries, &playing)
            .separators()
            .buttons(&[&t.as_usual])
            .shown(which == 0)
            .order("bar-icons", "", "", &entries, &icons)
            .separators()
            .buttons(&[&t.as_usual])
            .shown(which == 1)
            .head(&*t.controls)
            .switch("controls-docked", &*t.docked, &*t.docked_what, now.controls.docked)
            .slider("controls-opacity", &*t.opacity, "", 20..=100, now.controls.opacity)
            .unit("%")
            .usual(ControlsLook::default().opacity)
            .head(&*t.counter)
            .color("counter-color", &*t.counter_color, "", &counter_color(main, now))
            .slider("counter-opacity", &*t.opacity, "", 0..=100, now.counter.opacity)
            .unit("%")
            .usual(CounterLook::default().opacity)
            .slider("counter-round", &*t.rounding, "", 0..=20, now.counter.round)
            .usual(CounterLook::default().round)
            .button("counter-usual", &*t.counter, "", &t.as_usual);
    }

    /// What the user has done in the window.
    fn heard(self: &Rc<App>, event: &Event) {
        let heard = match &*self.options.borrow() {
            Some(options) => {
                let heard = options.looks.borrow_mut().hear(event, false, skins::system_is_dark());
                if heard != Heard::Nothing {
                    skins::keep(&options.looks.borrow(), &mut self.settings.borrow_mut());
                }
                heard
            }
            None => return,
        };
        if heard != Heard::Nothing {
            if heard == Heard::Keep {
                self.settings.borrow().save();
            }
            self.dress_anew();
            if matches!(event, Event::Colour { done: false, .. }) {
                self.show_colours();
            } else {
                self.show_options();
            }
            return;
        }
        match event {
            Event::Changed { key, value } => self.change(key, value),
            Event::Pressed { key, button } => self.button_pressed(key, *button),
            Event::Browse { key } => self.browse_storage(key),
            _ => (),
        }
    }

    /// One of the lines has another value: it counts at once.
    fn change(self: &Rc<App>, key: &str, value: &Value) {
        if let Some(command) = key.strip_prefix("key:") {
            // (The key with the sign of the system belongs to the desktop: the old one stays.)
            if !value.text().contains("Meta+") {
                self.keys.borrow_mut().set(command, Some(value.text()).filter(|key| !key.is_empty()));
            }
            return self.keys_changed();
        }
        if let Some(plugin) = key.strip_prefix("plugin:") {
            return self.switch_plugin(plugin, value.is_on());
        }
        if self.change_remote(key, value) || self.change_storage(key, value) {
            return;
        }
        if let Some(part) = key.strip_prefix("sub:") {
            return self.change_subtitle_look(part, value);
        }
        if key == "which" {
            if let Some(options) = &*self.options.borrow() {
                options.which.set(value.at());
            }
            return self.show_options();
        }
        let before = self.settings.borrow().clone();
        let mut new = before.clone();
        match key {
            "language" => {
                new.language =
                    value.at().checked_sub(1).and_then(|at| LANGUAGES.get(at)).copied().unwrap_or("").into();
            }
            "icon" => new.icon = ICONS.get(value.at()).copied().unwrap_or(ICONS[0]).into(),
            "one_window" => new.one_window = value.is_on(),
            "tray" => new.tray = value.is_on(),
            "tray-stays" => new.tray_stays = value.is_on(),
            "tray-look" => {
                new.tray_look = exocommon::tray::LOOKS.get(value.at()).copied().unwrap_or_default().into();
            }
            "letters" => new.letters = value.number(),
            "notify" => new.notify = value.is_on(),
            "menu_bar" => new.menu_bar = value.is_on(),
            "icon_bar" => new.icon_bar = value.is_on(),
            "bar-playing" => new.bar = toolbar::saved(&from_window(value.order()), toolbar::CONTROLS),
            "bar-icons" => new.icons = toolbar::saved(&from_window(value.order()), toolbar::ICON_BAR),
            "with_folder" => new.with_folder = value.is_on(),
            "go_on" => new.go_on = (value.at() as i32).into(),
            "subtitles" => new.subtitles = (value.at() as i32).into(),
            "evenly" => new.evenly = EVENLY.get(value.at()).copied().unwrap_or_default(),
            "passthrough" => new.passthrough = value.is_on(),
            "encode" => new.encode = value.is_on(),
            "decoder" => {
                new.decoder = match value.at() {
                    0 => AUTOMATIC,
                    at => decoder::ways().get(at - 1).copied().unwrap_or(PROCESSOR),
                }
                .into();
            }
            "draw_by_processor" => new.draw_by_processor = value.is_on(),
            "hdr_output" => new.hdr_output = OUTPUTS.get(value.at()).copied().unwrap_or_default(),
            "subtitle_site" => new.subtitle_site = value.text().trim().into(),
            "controls-docked" => new.controls.docked = value.is_on(),
            "controls-opacity" => new.controls.opacity = value.number(),
            "counter-color" => new.counter.color = value.text().into(),
            "counter-opacity" => new.counter.opacity = value.number(),
            "counter-round" => new.counter.round = value.number(),
            _ => return,
        }
        self.use_settings(&before, new);
        // (What belongs to the icon can only be chosen when it is there.)
        if key == "tray" {
            self.show_options();
        }
    }

    fn choose_layout(self: &Rc<App>, number: i32) {
        let before = self.settings.borrow().clone();
        let layout = LAYOUTS.get(number.max(0) as usize).copied().unwrap_or_default().into();
        self.use_settings(&before, Settings { layout, ..before.clone() });
        self.show_options();
    }

    fn button_pressed(self: &Rc<App>, key: &str, button: usize) {
        if let Some(tool) = key.strip_prefix("tool:") {
            return self.fit_tool(tool);
        }
        if let Some(plugin) = key.strip_prefix("plugin:") {
            return self.show_page(&format!("plugin-{plugin}"));
        }
        if self.press_storage(key, button) {
            return;
        }
        match (key, button) {
            ("forget", _) => self.forget(true),
            ("counter-usual", _) => {
                let before = self.settings.borrow().clone();
                self.use_settings(
                    &before,
                    Settings {
                        counter: CounterLook::default(),
                        controls: ControlsLook::default(),
                        ..before.clone()
                    },
                );
                self.show_options();
            }
            ("sub-usual", _) => {
                self.use_subtitle_look(SubtitleLook::default());
                if let Some(main) = self.window.upgrade() {
                    self.show_subtitle_look(&main);
                }
                self.settings.borrow().save();
                self.show_options();
            }
            ("subtitle_look", _) => {
                if let Some(main) = self.window.upgrade().filter(|_| self.player.is_usable()) {
                    main.set_panel(3);
                    self.offer_fonts(&main);
                    self.come_forward();
                }
            }
            ("keys-usual", _) => {
                self.keys.borrow_mut().reset();
                self.keys_changed();
            }
            ("bar-playing" | "bar-icons", _) => {
                let before = self.settings.borrow().clone();
                let mut new = before.clone();
                if key == "bar-icons" { &mut new.icons } else { &mut new.bar }.clear();
                self.use_settings(&before, new);
                self.show_options();
            }
            ("skins-folder", 0) => skins::open_own_folder(),
            ("menu", _) => self.integrate(button),
            ("plugins-folder", 0) => super::plugins::open_own_folder(),
            ("plugins-folder", _) => self.show_plugins(),
            ("tools-again", _) => self.look_at_status(),
            #[cfg(any(windows, target_os = "linux"))]
            ("open-recorder", _) => self.show_recorder(),
            ("open-converter", _) => self.show_converter(),
            ("code", _) => self.new_remote_code(),
            _ => (),
        }
    }

    fn show_page(&self, page: &str) {
        if let Some(options) = &*self.options.borrow() {
            options.all.edit(|all| all.open(page));
        }
    }

    /// The entry in the menu of the desktop. `button`: as they are listed in `list_system`.
    fn integrate(&self, button: usize) {
        let program = integrate::program_file();
        let put = button == 0 && integrate::state(&program) != IntegrationState::Installed;
        let icon = self.settings.borrow().icon_number();
        let done = if put { integrate::install(&program, icon) } else { integrate::remove() };
        if let Some(options) = &*self.options.borrow() {
            options.integration_error.replace(done.err().map(|err| err.to_string()).unwrap_or_default());
        }
        self.show_options();
    }

    fn keys_changed(&self) {
        self.settings.borrow_mut().keys = self.keys.borrow().changed().clone();
        self.settings.borrow().save();
        self.show_keys();
        // (Another command may have lost its key.)
        if let Some(options) = &*self.options.borrow() {
            let keys = self.keys.borrow();
            options.all.edit(|all| {
                for command in &COMMANDS {
                    let (line, keys) = (format!("key:{}", command.id), keys.of(command.id).join(", "));
                    if all.get(&line).is_some_and(|value| value.text() != keys) {
                        all.set(&line, keys.as_str());
                    }
                }
            });
        }
    }

    /// The menus ask for their keys again.
    pub fn show_keys(&self) {
        if let Some(window) = self.window.upgrade() {
            let keys = window.global::<crate::Keys>();
            keys.set_version(keys.get_version() + 1);
        }
    }

    /// The menus change these, too: the settings window that is kept has to know it.
    pub fn tell_options(&self) {
        if let Some(options) = &*self.options.borrow() {
            let now = self.settings.borrow();
            options.all.edit(|all| {
                for (key, on) in [
                    ("with_folder", now.with_folder),
                    ("passthrough", now.passthrough),
                    ("encode", now.encode),
                    ("menu_bar", now.menu_bar),
                    ("icon_bar", now.icon_bar),
                ] {
                    all.set(key, on);
                }
            });
        }
    }

    /// Writes them down, and does what is different now.
    fn use_settings(self: &Rc<App>, before: &Settings, new: Settings) {
        let Some(main) = self.window.upgrade() else { return };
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
        if (new.menu_bar, new.icon_bar, &new.layout, &new.bar, &new.icons)
            != (before.menu_bar, before.icon_bar, &before.layout, &before.bar, &before.icons)
        {
            self.fit_bar(&main);
            self.place();
        }
        if new.subtitle_site != before.subtitle_site {
            self.fit_subtitle_site(&main);
            self.fit_bar(&main);
        }
        if new.counter != before.counter {
            self.show_counter(&main);
        }
        if (&new.controls, &new.layout) != (&before.controls, &before.layout) {
            self.show_controls(&main);
        }
        if new.evenly != before.evenly {
            self.player.set_evenly(new.evenly);
        }
        if new.encode != before.encode {
            self.player.set_encode(new.encode);
        }
        if (&new.language, &new.icon) != (&before.language, &before.icon) {
            use_language_and_colours(&main, &new);
            self.dress_all();
            self.show_keys();
            self.new_icon_for_menu();
            self.show_options();
        }
        if new.letters != before.letters {
            self.dress_anew();
            self.show_options();
        }
        if (new.tray, &new.tray_look, &new.icon, &new.language)
            != (before.tray, &before.tray_look, &before.icon, &before.language)
        {
            self.fit_tray();
        }
        self.player.set_subtitle_rule(new.subtitles, language(&main));
    }
}

impl App {
    /// The controls while they lie over the picture, for the window and its panel.
    pub fn show_controls(&self, main: &MainWindow) {
        let settings = self.settings.borrow();
        let values = ControlsValues {
            can_dock: toolbar::can_dock(toolbar::layout(&settings.layout)),
            docked: settings.controls.docked,
            opacity: settings.controls.opacity,
            color: color(&counter_color(main, &settings), 0),
            counter_opacity: settings.counter.opacity,
            round: settings.counter.round,
        };
        main.set_controls_look(values);
        self.show_counter(main);
    }

    pub fn change_controls(&self, what: impl FnOnce(&mut ControlsLook)) {
        what(&mut self.settings.borrow_mut().controls);
        self.controls_changed();
    }

    /// Something was changed in the panel. `None`: everything as usual.
    pub fn take_controls(&self, values: &ControlsValues) {
        let Some(main) = self.window.upgrade() else { return };
        let shown = color(&counter_color(&main, &self.settings.borrow()), 0);
        {
            let mut settings = self.settings.borrow_mut();
            settings.controls = ControlsLook { docked: values.docked, opacity: values.opacity };
            (settings.counter.opacity, settings.counter.round) = (values.counter_opacity, values.round);
            if values.color.alpha() == 0 {
                settings.counter.color.clear();
            } else if values.color != shown {
                settings.counter.color = super::panels::text(values.color);
            }
        }
        self.controls_changed();
    }

    fn controls_changed(&self) {
        self.settings.borrow().save();
        if let Some(main) = self.window.upgrade() {
            self.show_controls(&main);
            self.fit_bar(&main);
        }
        if self.options.borrow().is_some() {
            self.show_options();
        }
    }

    /// The box below the time beside the slider.
    pub fn show_counter(&self, main: &MainWindow) {
        let look = self.settings.borrow().counter.clone();
        main.global::<Counters>().set_look(crate::CounterLook {
            own: !look.color.is_empty(),
            color: color(&look.color, 0),
            opacity: look.opacity,
            round: look.round,
        });
    }
}

/// The color of that box: without one of its own that of the text, which it is a trace of.
fn counter_color(main: &MainWindow, now: &Settings) -> String {
    if !now.counter.color.is_empty() {
        return now.counter.color.clone();
    }
    let text = main.get_text_color();
    exocommon::skin::Rgb([text.red(), text.green(), text.blue()]).text()
}

/// Behind the title in a menu, which has a column for it, or in brackets on a button: the first key is enough there.
pub fn behind_title(keys: &Keys, id: &str, language: &str, in_menu: bool) -> String {
    let Some(key) = keys.of(id).first().map(|key| shown(key, language)) else { return String::new() };
    if in_menu {
        format!("\t{key}")
    } else {
        format!("  ({key})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_between_the_buttons() {
        let rows = toolbar::rows(&toolbar::chosen(&[], toolbar::ICON_BAR));
        let shown = for_window(rows.clone());
        assert_eq!(shown.iter().filter(|(id, on)| id == Entry::LINE && *on).count(), 2);
        assert!(shown.iter().all(|(id, _)| id != toolbar::LINE));
        assert_eq!(from_window(&shown), rows);
        // Nothing was changed, so nothing is written down.
        assert!(toolbar::saved(&from_window(&shown), toolbar::ICON_BAR).is_empty());
    }

    /// The names of keys in the settings file are the same in the common window.
    #[test]
    fn keys_have_the_same_names_there() {
        for command in &COMMANDS {
            for key in Keys::default().of(command.id) {
                assert_eq!(exocommon::keys::shown(&key, 1), shown(&key, "de"), "{key}");
                assert_eq!(exocommon::keys::shown(&key, 2), shown(&key, "hu"), "{key}");
            }
        }
        let common = exocommon::keys::name("n", true, true, true, false);
        assert_eq!(common, crate::keys::name("n", true, true, true));
    }

    #[test]
    fn the_pictures_of_the_program_icons() {
        assert!(PICTURES.iter().all(|svg| slint::Image::load_from_svg_data(svg.as_bytes()).is_ok()));
    }
}
