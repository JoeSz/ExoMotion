//! The plugins in the window: their actions in the menu, their pages in the settings, and the one that is running.
use super::{options, App};
use crate::plugins::{
    self, in_language, Found, Given, Input, Kind, Media, Plugin, Switched, CAST, CUTTER, RECORDER, REMOTE,
    SUBTITLES,
};
use crate::{Entry, MainWindow, SettingsTexts, TextWindow, Words};
use exocommon::Looks;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

enum News {
    Progress(f32),
    End(Result<Given, String>),
}

struct Running {
    name: String,
    stop: Arc<AtomicBool>,
    news: Receiver<News>,
}

#[derive(Default)]
pub struct Plugins {
    found: RefCell<Vec<Found>>,
    /// The actions in the menu: the folder of the plugin and the action.
    offered: RefCell<Vec<(String, String)>>,
    running: RefCell<Option<Running>>,
    text: RefCell<Option<TextWindow>>,
}

impl App {
    fn switched(&self) -> Switched {
        let settings = self.settings.borrow();
        Switched { on: settings.plugins.on.clone(), off: settings.plugins.off.clone() }
    }

    /// A plugin that is switched on and can be used.
    pub fn plugin(&self, id: &str) -> Option<Plugin> {
        let switched = self.switched();
        let found = self.plugins.found.borrow();
        let found = found.iter().find(|found| found.id == id && found.is_on(&switched))?;
        found.plugin.as_ref().ok().cloned()
    }

    /// Looks into the folders and fills the menu.
    pub fn offer_plugins(&self) {
        let Some(window) = self.window.upgrade() else { return };
        self.plugins.found.replace(plugins::all());
        let (switched, language) = (self.switched(), options::language(&window));
        let (mut entries, mut offered) = (Vec::new(), Vec::new());
        for found in self.plugins.found.borrow().iter().filter(|found| found.is_on(&switched)) {
            let Ok(plugin) = &found.plugin else { continue };
            for action in &plugin.actions {
                let name = in_language(&action.labels, &action.label, &language);
                // `chosen`: it needs a file that is open.
                let chosen = action.input == Input::File;
                entries.push(Entry { name: name.into(), id: "".into(), chosen });
                offered.push((found.id.clone(), action.id.clone()));
            }
        }
        // Two plugins with an action of the same name: whose is it?
        let names: Vec<_> = entries.iter().map(|entry: &Entry| entry.name.clone()).collect();
        for (entry, (id, _)) in entries.iter_mut().zip(&offered) {
            if names.iter().filter(|name| **name == entry.name).count() > 1 {
                let plugin = self
                    .plugin(id)
                    .map(|plugin| in_language(&plugin.names, &plugin.name, &language).to_string());
                entry.name = format!("{}: {}", plugin.unwrap_or_default(), entry.name).into();
            }
        }
        window.set_plugin_actions(ModelRc::new(VecModel::from(entries)));
        self.plugins.offered.replace(offered);
        window.set_can_record(self.plugin(RECORDER).is_some());
        window.set_can_cast(self.plugin(CAST).is_some());
        window.set_can_find_subtitles(self.plugin(SUBTITLES).is_some());
        window.set_can_cut(self.plugin(CUTTER).is_some());
        if !window.get_can_cut() {
            window.set_cutting(false);
        }
        #[cfg(any(windows, target_os = "linux"))]
        self.start_hot_key();
    }

    pub fn run_plugin(&self, number: i32) {
        let chosen = self.plugins.offered.borrow().get(number as usize).cloned();
        let Some((plugin, action)) = chosen.and_then(|(id, action)| Some((self.plugin(&id)?, action))) else {
            return;
        };
        let (Some(window), true) = (self.window.upgrade(), self.plugins.running.borrow().is_none()) else {
            return;
        };
        let language = options::language(&window);
        let label = plugin.actions.iter().find(|one| one.id == action);
        let name =
            label.map(|one| in_language(&one.labels, &one.label, &language)).unwrap_or_default().to_string();
        let state = self.player.state();
        let media = Media { file: state.file.unwrap_or_default(), position: state.position };
        let (send, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.plugins.running.replace(Some(Running { name, stop: stop.clone(), news }));
        std::thread::spawn(move || {
            let mut report = |part| drop(send.send(News::Progress(part)));
            let end = plugins::run(&plugin, &action, &media, &mut report, &stop);
            let _ = send.send(News::End(end));
        });
    }

    pub fn stop_plugin(&self) {
        if let Some(running) = &*self.plugins.running.borrow() {
            running.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Ten times a second.
    pub fn watch_plugins(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let mut running = self.plugins.running.borrow_mut();
        let Some(now) = &*running else { return };
        let mut end = None;
        for news in now.news.try_iter() {
            match news {
                News::Progress(part) => window.set_plugin_part(part.clamp(0.0, 1.0)),
                News::End(given) => end = Some(given),
            }
        }
        window.set_plugin_running(now.name.as_str().into());
        let Some(end) = end else { return };
        let name = now.name.clone();
        *running = None;
        drop(running);
        window.set_plugin_running("".into());
        window.set_plugin_part(0.0);
        let words = window.global::<Words>();
        match end {
            Err(why) if why.is_empty() => window.invoke_show_note(words.invoke_plugin_stopped(name.into())),
            Err(why) => window.invoke_show_note(words.invoke_plugin_failed(name.into(), why.into())),
            Ok(given) => {
                if let Some(text) = given.text {
                    self.show_text(&name, &text);
                }
                if let Some(file) = given.file {
                    self.open(vec![file]);
                }
            }
        }
    }

    pub fn dress_text_window(&self) {
        self.plugins.text.borrow().iter().for_each(super::skins::dress);
    }

    fn show_text(&self, title: &str, text: &str) {
        let mut borrowed = self.plugins.text.borrow_mut();
        if borrowed.is_none() {
            *borrowed = TextWindow::new().ok();
        }
        let Some(window) = &*borrowed else { return };
        super::skins::dress(window);
        window.set_name(title.into());
        window.set_text(text.into());
        let weak = window.as_weak();
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });
        let _ = window.show();
    }

    // The pages of the settings

    /// Reads the folders again and shows what is there.
    pub fn show_plugins(&self) {
        self.offer_plugins();
        self.show_options();
    }

    /// The page with all of them, and one for each that is on. `open`: the page that is open stays, also when its plugin was just switched off.
    pub fn list_plugins(
        &self,
        all: &mut exocommon::Settings,
        main: &MainWindow,
        looks: &Looks,
        t: &SettingsTexts,
        open: &str,
    ) {
        struct Shown<'a> {
            id: &'a str,
            own: bool,
            plugin: Option<&'a Plugin>,
            on: bool,
            name: String,
            what: String,
            problem: bool,
            icon: String,
        }
        let (switched, language) = (self.switched(), options::language(main));
        let found = self.plugins.found.borrow();
        let rows: Vec<Shown> = found
            .iter()
            .map(|found| {
                let plugin = found.plugin.as_ref().ok();
                let of = |names: fn(&Plugin) -> (&plugins::Names, &String)| {
                    plugin.map(|plugin| in_language(names(plugin).0, names(plugin).1, &language).to_string())
                };
                let kind = match &found.plugin {
                    Err(problem) => t.plugin_problem.replace("{}", problem),
                    Ok(plugin) if plugin.kind == Kind::Library => t.plugin_library.to_string(),
                    Ok(_) => t.plugin_program.to_string(),
                };
                let about = of(|plugin| (&plugin.abouts, &plugin.about)).unwrap_or_default();
                Shown {
                    id: &found.id,
                    own: found.own,
                    plugin,
                    on: found.is_on(&switched),
                    name: of(|plugin| (&plugin.names, &plugin.name)).unwrap_or_else(|| found.id.clone()),
                    what: if about.is_empty() { kind } else { format!("{about}\n{kind}") },
                    problem: plugin.is_none(),
                    icon: super::skins::plugin_icon(looks.icons_from(), &found.id),
                }
            })
            .collect();
        let mut page =
            super::skins::with_icon(all.common("plugins").group(), looks.icons_from(), "page-plugins")
                .note(&*t.plugins_note);
        if rows.is_empty() {
            page = page.note(&*t.no_plugin);
        }
        for row in &rows {
            let key = format!("plugin:{}", row.id);
            page = page.item(&key, &row.icon, &*row.name, &*row.what, Some(row.on)).bad(row.problem);
            if let Some(plugin) = row.plugin {
                page = page.badge(&plugin.version, 0);
            }
            if row.on && !row.problem {
                page = page.buttons(&[&t.settings]);
            }
            page = page.enabled(!row.problem || row.on);
        }
        let folder = plugins::own_folder().unwrap_or_default().display().to_string();
        page.item("plugins-folder", "folder", &*t.plugins_folder, folder, None)
            .buttons(&[&t.open_folder, &t.look_again]);
        for row in rows {
            let key = format!("plugin-{}", row.id);
            if !row.on && key != open {
                continue;
            }
            let version =
                row.plugin.map(|plugin| plugin.version.as_str()).filter(|version| !version.is_empty());
            let version = version.map(|version| format!("\n{}", t.version.replace("{}", version)));
            let what = format!("{}{}", row.what, version.unwrap_or_default());
            let mut page = all.page(&key, &*row.name, &row.icon).below().head(&*row.name);
            page = page.switch(&format!("plugin:{}", row.id), &*t.switched_on, what, row.on);
            let actions = row.plugin.map(|plugin| plugin.actions.iter()).into_iter().flatten();
            let offers: Vec<_> = actions.map(|one| in_language(&one.labels, &one.label, &language)).collect();
            if !offers.is_empty() {
                page = page.note(t.offers.replace("{}", &offers.join(", ")));
            }
            // What only ours have.
            let usable = row.on && !row.problem;
            match row.id {
                RECORDER if row.own && usable => {
                    page.button("open-recorder", &*t.record, &*t.record_what, &t.open);
                }
                CUTTER if row.own && usable => {
                    page.button("open-converter", &*t.convert, &*t.convert_what, &t.open);
                }
                CAST if row.own => drop(page.note(&*t.cast_what)),
                SUBTITLES if row.own => self.list_site(page.note(&*t.subtitles_what), t),
                REMOTE if row.own && usable => self.list_remote(page, t),
                _ => (),
            }
        }
    }

    pub fn switch_plugin(&self, id: &str, on: bool) {
        let own = self.plugins.found.borrow().iter().any(|found| found.id == id && found.own);
        let mut settings = self.settings.borrow_mut();
        // Only what is not usual is written down.
        let list = if own { &mut settings.plugins.off } else { &mut settings.plugins.on };
        list.retain(|other| other != id);
        if on != own {
            list.push(id.into());
        }
        settings.save();
        drop(settings);
        self.show_plugins();
        if id == REMOTE {
            self.fit_remote();
        }
    }
}

/// Where the user puts plugins.
pub fn open_own_folder() {
    let Some(folder) = plugins::own_folder() else { return };
    let _ = std::fs::create_dir_all(&folder);
    open_folder(&folder);
}

/// In the browser.
pub fn open_address(address: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let (open, address) = (wide("open"), wide(address));
        let none = std::ptr::null();
        // SAFETY: both texts end with 0 and live until the call is over.
        unsafe {
            ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), address.as_ptr(), none, none, SW_SHOWNORMAL)
        };
    }
    #[cfg(not(windows))]
    open_folder(std::path::Path::new(address));
}

/// In the program of the desktop for files.
pub fn open_folder(folder: &std::path::Path) {
    let program = match std::env::consts::OS {
        "windows" => "explorer.exe",
        "macos" => "open",
        _ => "xdg-open",
    };
    let _ = std::process::Command::new(program).arg(folder).spawn();
}
