//! Addresses and the window: opening them, the quality, waiting, saving a video, and the page "Status" of the settings.
use super::App;
use crate::player::State;
use crate::web::{self, address, format, is_address, is_page, Health, Tool, Tools, Update};
use crate::{MainWindow, SettingsWindow, ToolRow, Words};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// In the order of the menu.
pub const QUALITIES: [i32; 7] = [0, 2160, 1440, 1080, 720, 480, -1];
/// Something that takes no longer is not worth a word.
const PATIENCE: Duration = Duration::from_millis(700);

/// The programs on this computer. Looking for them takes a second, so it is done beside, and only when somebody needs them.
#[derive(Default)]
pub struct Search {
    looking: Option<Receiver<Tools>>,
    pub found: Option<Tools>,
    /// An address waits for them, and since when; and whether it came by itself.
    waiting: Option<(String, bool, Instant)>,
    /// What a program told when it was updated.
    told: String,
    updating: Option<Receiver<String>>,
}

pub struct Saving {
    child: Arc<Mutex<Child>>,
    /// Percent, then how it ended.
    news: Receiver<Result<String, Result<(), String>>>,
}

impl App {
    pub fn look_for_tools(&self) {
        let mut search = self.search.borrow_mut();
        if search.looking.is_none() {
            let (send, looking) = channel();
            std::thread::spawn(move || drop(send.send(Tools::find())));
            search.looking = Some(looking);
        }
    }

    /// The page of a video site: yt-dlp has to be known before. `true`: it waits for that and is played a moment later.
    pub fn has_to_wait(&self, file: &str, by_itself: bool) -> bool {
        let mut search = self.search.borrow_mut();
        search.waiting = None;
        if !is_page(file) || search.found.is_some() {
            return false;
        }
        search.waiting = Some((file.into(), by_itself, Instant::now()));
        drop(search);
        self.look_for_tools();
        true
    }

    /// Before an address is opened: how it shall come.
    pub fn prepare_address(&self, file: &str) {
        if !is_address(file) {
            return;
        }
        let (search, mpv) = (self.search.borrow(), self.player.mpv());
        mpv.set("ytdl-format", &format(self.settings.borrow().quality));
        if let Some(tools) = &search.found {
            mpv.set("ytdl-raw-options", &tools.raw_options());
            if let Some(tool) = &tools.yt_dlp {
                mpv.set("script-opts", &format!("ytdl_hook-ytdl_path={}", tool.place.display()));
            }
        }
    }

    /// Ten times a second.
    pub fn watch_web(&self, window: &MainWindow, state: &State) {
        let mut search = self.search.borrow_mut();
        if let Some(found) = search.looking.as_ref().and_then(|looking| looking.try_recv().ok()) {
            search.looking = None;
            search.found = Some(found);
            drop(search);
            self.show_status();
            search = self.search.borrow_mut();
        }
        if let Some(told) = search.updating.as_ref().and_then(|updating| updating.try_recv().ok()) {
            search.updating = None;
            search.told = told;
            drop(search);
            self.look_for_tools();
            self.show_status();
            search = self.search.borrow_mut();
        }
        let too_long = |since: &Instant| since.elapsed() > Duration::from_secs(8);
        let ready =
            search.found.is_some() || search.waiting.as_ref().is_some_and(|(.., since)| too_long(since));
        let waited = if ready { search.waiting.take() } else { None };
        let still_waiting = search.waiting.is_some();
        drop(search);
        if let Some((file, by_itself, _)) = waited {
            self.play_now(&file, by_itself);
        }
        self.show_waiting(window, state, still_waiting);
        self.watch_saving(window);
    }

    /// "Opening ...", "Loading: 40 %"
    fn show_waiting(&self, window: &MainWindow, state: &State, for_tools: bool) {
        let opening = for_tools || state.opening;
        let buffering = state.detail("paused-for-cache") == "yes";
        let since = if opening || buffering {
            Some(self.waiting_since.get().unwrap_or_else(Instant::now))
        } else {
            None
        };
        self.waiting_since.set(since);
        let words = window.global::<Words>();
        window.set_busy(if since.is_none_or(|since| since.elapsed() < PATIENCE) {
            "".into()
        } else if opening {
            words.invoke_opening()
        } else {
            words.invoke_buffering(state.detail("cache-buffering-state").parse().unwrap_or(0))
        });
    }

    /// What was typed. `false`: this is no address.
    pub fn open_address(&self, text: &str) -> bool {
        let Some(address) = address(text) else { return false };
        self.open(vec![address]);
        true
    }

    /// An address that could not be played: what may help.
    pub fn hint(&self, window: &MainWindow, file: &str) -> String {
        let (search, words) = (self.search.borrow(), window.global::<Words>());
        let Some(tools) = search.found.as_ref().filter(|_| is_page(file)) else { return String::new() };
        match &tools.yt_dlp {
            None => words.invoke_yt_dlp_missing().into(),
            Some(tool) if tool.health == Health::Old => words.invoke_yt_dlp_old().into(),
            Some(_) if tools.runtime().is_none_or(|(_, tool)| tool.health != Health::Good) => {
                words.invoke_no_runtime().into()
            }
            Some(_) => String::new(),
        }
    }

    pub fn show_quality(&self, window: &MainWindow) {
        let now = self.settings.borrow().quality;
        window.set_quality(QUALITIES.iter().position(|quality| *quality == now).unwrap_or(0) as i32);
    }

    /// Counts at once: a page is opened again at the same place.
    pub fn pick_quality(&self, window: &MainWindow, number: i32) {
        let quality = QUALITIES.get(number as usize).copied().unwrap_or(0);
        self.settings.borrow_mut().quality = quality;
        self.settings.borrow().save();
        self.show_quality(window);
        let state = self.player.state();
        if let Some(file) = state.file.filter(|file| is_page(file)) {
            self.prepare_address(&file);
            self.player.open_at(&file, if state.duration > 0.0 { state.position } else { 0.0 });
        }
    }

    // Saving a video

    pub fn toggle_saving(&self, window: &MainWindow) {
        let words = window.global::<Words>();
        if let Some(saving) = self.saving.take() {
            if let Ok(mut child) = saving.child.lock() {
                let _ = child.kill();
            }
            window.set_saving("".into());
            window.invoke_show_note(words.invoke_saving_stopped());
            return;
        }
        let Some(file) = self.player.state().file.filter(|file| file.starts_with("http")) else { return };
        let search = self.search.borrow();
        let Some((tools, tool)) =
            search.found.as_ref().and_then(|tools| Some((tools, tools.yt_dlp.as_ref()?)))
        else {
            drop(search);
            // (Not looked for yet: then it is known in a moment.)
            self.look_for_tools();
            window.invoke_show_note(words.invoke_yt_dlp_missing());
            return;
        };
        let folder = directories::UserDirs::new();
        let folder = folder.map(|dirs| dirs.video_dir().unwrap_or(dirs.home_dir()).join("ExoMotion"));
        let folder = folder.unwrap_or_else(|| std::env::temp_dir().join("ExoMotion"));
        let words_for_it = tools.save_words(&file, self.settings.borrow().quality, &folder);
        let started = std::fs::create_dir_all(&folder).and_then(|()| {
            web::command(&tool.place).args(words_for_it).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        });
        match started {
            Ok(child) => {
                window.set_saving("0%".into());
                window.invoke_show_note(words.invoke_saving_to(folder.display().to_string().into()));
                self.saving.replace(Some(follow(child)));
            }
            Err(err) => window.invoke_show_note(words.invoke_saving_failed(err.to_string().into())),
        }
    }

    fn watch_saving(&self, window: &MainWindow) {
        let mut saving = self.saving.borrow_mut();
        let Some(news) = saving.as_ref().and_then(|saving| saving.news.try_iter().last()) else { return };
        let words = window.global::<Words>();
        match news {
            Ok(percent) => window.set_saving(percent.into()),
            Err(end) => {
                *saving = None;
                window.set_saving("".into());
                window.invoke_show_note(match end {
                    Ok(()) => words.invoke_saving_done(),
                    Err(reason) => words.invoke_saving_failed(reason.into()),
                });
            }
        }
    }

    pub fn stop_saving(&self) {
        if let Some(saving) = self.saving.take() {
            if let Ok(mut child) = saving.child.lock() {
                let _ = child.kill();
            }
        }
    }

    // The page "Status"

    pub fn show_status(&self) {
        let options = self.options.borrow();
        let Some(window) = &*options else { return };
        let (search, state) = (self.search.borrow(), self.player.state());
        window.set_looking_for_tools(search.looking.is_some());
        window.set_updating(search.updating.is_some());
        window.set_update_told(search.told.as_str().into());
        let row = |name: &str, what: i32, tool: Option<&Tool>| ToolRow {
            name: name.into(),
            what,
            version: tool.map(|tool| tool.version.as_str()).unwrap_or_default().into(),
            health: match tool.map(|tool| tool.health) {
                Some(Health::Good) => 0,
                Some(Health::Old) => 1,
                None => 2,
            },
            by_itself: tool.is_some_and(|tool| matches!(tool.update, Update::Itself(_))),
            words: match tool.map(|tool| &tool.update) {
                Some(Update::Type(words)) => words.as_str().into(),
                Some(Update::Itself(_)) => "".into(),
                None => web::install_words(what == 2).into(),
            },
        };
        let inside = |name: &str, what: i32, version: &str| ToolRow {
            name: name.into(),
            what,
            version: version.into(),
            health: 0,
            by_itself: false,
            words: "".into(),
        };
        let mut rows = vec![
            inside("ExoMotion", 0, env!("CARGO_PKG_VERSION")),
            inside("mpv", 0, state.detail("mpv-version").trim_start_matches("mpv ")),
            inside("FFmpeg", 1, state.detail("ffmpeg-version")),
        ];
        if let Some(tools) = &search.found {
            rows.push(row("yt-dlp", 2, tools.yt_dlp.as_ref()));
            match tools.runtime() {
                Some((name, tool)) => rows.push(row(name, 3, Some(tool))),
                None => rows.push(row("Deno", 3, None)),
            }
        }
        window.set_tools(ModelRc::new(VecModel::from(rows)));
    }

    /// The button "Update", for a program that does it itself.
    fn update_tool(&self, name: &str) {
        let mut search = self.search.borrow_mut();
        let tools = search.found.clone().unwrap_or_default();
        let tool = if name == "yt-dlp" { tools.yt_dlp } else { tools.deno };
        let Some(Tool { place, update: Update::Itself(word), .. }) = tool else { return };
        if search.updating.is_some() {
            return;
        }
        let (send, updating) = channel();
        std::thread::spawn(move || {
            let told = web::run(&place, &[word]).unwrap_or_default();
            send.send(told.lines().last().unwrap_or_default().to_string())
        });
        search.updating = Some(updating);
        search.told.clear();
        drop(search);
        self.show_status();
    }

    /// The settings are open: are these programs still there, and new enough?
    pub fn look_at_status(&self) {
        self.player.mpv().ask("mpv-version");
        self.player.mpv().ask("ffmpeg-version");
        self.look_for_tools();
        self.show_status();
    }

    pub fn connect_status(self: &std::rc::Rc<App>, window: &SettingsWindow) {
        let app = self.clone();
        window.on_look_for_tools(move || app.look_at_status());
        let app = self.clone();
        window.on_update_tool(move |name| app.update_tool(&name));
    }
}

/// Reads what yt-dlp tells until it ends.
fn follow(mut child: Child) -> Saving {
    let (send, news) = channel();
    let (out, errors) = (child.stdout.take(), child.stderr.take());
    let child = Arc::new(Mutex::new(child));
    let ended = child.clone();
    std::thread::spawn(move || {
        // (Both at once: a full pipe would stop it.)
        let reason = std::thread::spawn(move || {
            let lines =
                errors.into_iter().flat_map(|errors| BufReader::new(errors).lines().map_while(Result::ok));
            lines.filter(|line| line.starts_with("ERROR")).last().unwrap_or_default()
        });
        for line in out.into_iter().flat_map(|out| BufReader::new(out).lines().map_while(Result::ok)) {
            if let Some(percent) = line.strip_prefix("EXO ") {
                let _ = send.send(Ok(percent.trim().to_string()));
            }
        }
        let reason = reason.join().unwrap_or_default();
        let good = ended.lock().is_ok_and(|mut child| child.wait().is_ok_and(|status| status.success()));
        let _ = send.send(Err(if good { Ok(()) } else { Err(reason) }));
    });
    Saving { child, news }
}
