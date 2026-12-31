//! Addresses and the window: opening them, the quality, waiting, saving a video, and the page "Status" of the settings.
use super::setup::{self, Reason};
use super::App;
use crate::live::{self, Way};
use crate::player::State;
use crate::setup::Thing;
use crate::web::{self, address, format, is_address, is_page, Health, Tool, Tools, Update};
use crate::{MainWindow, SettingsTexts, Words};
use exocommon::settings::Maker;
use slint::ComponentHandle;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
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
    /// Of ffmpeg: it finishes the file when it hears a "q".
    input: Option<ChildStdin>,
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
            self.show_options();
            search = self.search.borrow_mut();
        }
        if let Some(told) = search.updating.as_ref().and_then(|updating| updating.try_recv().ok()) {
            search.updating = None;
            search.told = told;
            drop(search);
            self.look_for_tools();
            self.show_options();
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

    /// An address could not be played: is something missing for it? Then it can be set up, and the page is opened again.
    pub fn offer_for_page(&self, file: &str) {
        let (search, Some(window)) = (self.search.borrow(), self.window.upgrade()) else { return };
        let Some(tools) = search.found.as_ref().filter(|_| is_page(file)) else { return };
        let mut things = Vec::new();
        if tools.yt_dlp.as_ref().is_none_or(|tool| tool.health == Health::Old) {
            things.push(Thing::YtDlp);
        }
        let runs = tools.runtime().is_some_and(|(_, tool)| tool.health == Health::Good);
        if !runs && file.contains("youtu") {
            things.push(Thing::Deno);
        }
        if !things.is_empty() {
            let (weak, file) = (window.as_weak(), file.to_string());
            setup::offer(&things, Reason::Pages, false, move || {
                if let Some(window) = weak.upgrade() {
                    window.invoke_tools_changed(file.as_str().into());
                }
            });
        }
    }

    /// The button on the page "Status".
    fn set_up_tool(self: &std::rc::Rc<App>, name: &str) {
        let thing = if name == "yt-dlp" { Thing::YtDlp } else { Thing::Deno };
        let app = self.clone();
        setup::offer(&[thing], Reason::Pages, true, move || {
            app.search.borrow_mut().found = None;
            app.look_at_status();
        });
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
        // A stream is only finished: the end is told as that of every other one (`watch_saving`).
        if let Some(input) = self.saving.borrow_mut().as_mut().and_then(|saving| saving.input.take()) {
            return finish(input);
        }
        if let Some(saving) = self.saving.take() {
            if let Ok(mut child) = saving.child.lock() {
                let _ = child.kill();
            }
            window.set_saving("".into());
            window.invoke_tell(words.invoke_saving_stopped(), 0, "".into());
            return;
        }
        let state = self.player.state();
        let Some(file) = state.file.clone().filter(|file| is_address(file)) else { return };
        let folder = directories::UserDirs::new();
        let folder = folder.map(|dirs| dirs.video_dir().unwrap_or(dirs.home_dir()).join("ExoMotion"));
        let folder = folder.unwrap_or_else(|| std::env::temp_dir().join("ExoMotion"));
        if let Way::Stream(parts) = live::way(&file, state.page.as_ref()) {
            return self.save_stream(window, &parts, &folder, &state.title());
        }
        let search = self.search.borrow();
        let Some((tools, tool)) =
            search.found.as_ref().and_then(|tools| Some((tools, tools.yt_dlp.as_ref()?)))
        else {
            drop(search);
            // (Not looked for yet: then it is known in a moment.)
            self.look_for_tools();
            window.invoke_tell(words.invoke_yt_dlp_missing(), 3, "".into());
            return;
        };
        let words_for_it = tools.save_words(&file, self.settings.borrow().quality, &folder);
        let started = std::fs::create_dir_all(&folder).and_then(|()| {
            web::command(&tool.place).args(words_for_it).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        });
        match started {
            Ok(child) => {
                window.set_saving("0%".into());
                window.invoke_tell(words.invoke_saving_to(folder.display().to_string().into()), 0, "".into());
                self.saving.replace(Some(follow_video(child)));
            }
            Err(err) => window.invoke_tell(words.invoke_saving_failed(err.to_string().into()), 2, "".into()),
        }
    }

    /// "Save this stream" and not "Save this video".
    pub fn saves_a_stream(&self, state: &State) -> bool {
        let file = state.file.as_deref().filter(|file| is_address(file));
        file.is_some_and(|file| live::way(file, state.page.as_ref()) != Way::Video)
    }

    fn save_stream(&self, window: &MainWindow, parts: &[live::Part], folder: &Path, title: &str) {
        let words = window.global::<Words>();
        let Some(ffmpeg) = super::cutter::tool("ffmpeg") else {
            return window.invoke_tell(words.invoke_stream_needs_ffmpeg(), 3, "".into());
        };
        let started = std::fs::create_dir_all(folder).and_then(|()| {
            let mut command = web::command(&ffmpeg);
            command.args(live::words(parts, &live::target(folder, title)));
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        });
        match started {
            Ok(child) => {
                window.set_saving("0:00".into());
                window.invoke_tell(words.invoke_saving_to(folder.display().to_string().into()), 0, "".into());
                self.saving.replace(Some(follow_stream(child)));
            }
            Err(err) => window.invoke_tell(words.invoke_saving_failed(err.to_string().into()), 2, "".into()),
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
                let (text, tone) = match end {
                    Ok(()) => (words.invoke_saving_done(), 1),
                    Err(reason) => (words.invoke_saving_failed(reason.into()), 2),
                };
                self.notify_ready(window, &text);
                window.invoke_tell(text, tone, "".into());
            }
        }
    }

    pub fn stop_saving(&self) {
        if let Some(mut saving) = self.saving.take() {
            if let Some(input) = saving.input.take() {
                finish(input);
                // (The program ends: it gets a moment for the end of the file. Without it the file can be played, too.)
                let until = Instant::now() + Duration::from_secs(3);
                while Instant::now() < until {
                    match saving.news.recv_timeout(Duration::from_millis(100)) {
                        Ok(Ok(_)) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
            if let Ok(mut child) = saving.child.lock() {
                let _ = child.kill();
            }
        }
    }

    // The page "Status"

    /// One line for each program: its version, and what can be done when it is old or missing.
    pub fn list_status(&self, mut page: Maker<'_>, t: &SettingsTexts) {
        let (search, state) = (self.search.borrow(), self.player.state());
        let mpv = state.detail("mpv-version").trim_start_matches("mpv ").to_string();
        page = page
            .item("exomotion", "", concat!("ExoMotion  ", env!("CARGO_PKG_VERSION")), "", None)
            .badge("✓", 1)
            .item("mpv", "", format!("mpv  {mpv}"), "", None)
            .badge("✓", 1)
            .item(
                "ffmpeg",
                "",
                format!("FFmpeg  {}", state.detail("ffmpeg-version")),
                &*t.status_ffmpeg,
                None,
            )
            .badge("✓", 1);
        if let Some(tools) = &search.found {
            let (deno, runtime) = tools.runtime().map_or(("Deno", None), |(name, tool)| (name, Some(tool)));
            for (name, tool, what) in
                [("yt-dlp", tools.yt_dlp.as_ref(), &t.status_ytdlp), (deno, runtime, &t.status_deno)]
            {
                let version = tool.map(|tool| tool.version.as_str()).unwrap_or_default();
                let (health, tone) = match tool.map(|tool| tool.health) {
                    Some(Health::Good) => ("✓", 1),
                    Some(Health::Old) => (&*t.old, 2),
                    None => (&*t.missing, 2),
                };
                page = page.item(&format!("tool:{name}"), "", format!("{name}  {version}"), &**what, None);
                page = page.badge(health, tone).enabled(search.updating.is_none());
                let words = match tool.map(|tool| &tool.update) {
                    Some(Update::Itself(_)) => {
                        page = page.buttons(&[&t.update]);
                        continue;
                    }
                    _ if tone == 1 => continue,
                    Some(Update::Type(words)) => words.as_str().to_string(),
                    None => web::install_words(name == "yt-dlp"),
                };
                page = page.buttons(&[&t.set_up]);
                // (A field, so that it can be copied.)
                if !words.is_empty() {
                    page = page.text(&format!("words:{name}"), "", "", "", &words).full().read_only();
                }
            }
        }
        for (told, text) in [
            (search.looking.is_some(), &*t.looking),
            (search.updating.is_some(), &*t.updating),
            (!search.told.is_empty(), search.told.as_str()),
        ] {
            if told {
                page = page.note(text);
            }
        }
        page.button("tools-again", "", "", &t.look_again).enabled(search.looking.is_none());
    }

    /// The button beside one of them.
    pub fn fit_tool(self: &std::rc::Rc<App>, name: &str) {
        let tools = self.search.borrow().found.clone().unwrap_or_default();
        let tool = if name == "yt-dlp" { tools.yt_dlp } else { tools.deno };
        if tool.is_some_and(|tool| matches!(tool.update, Update::Itself(_))) {
            self.update_tool(name);
        } else {
            self.set_up_tool(name);
        }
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
        self.show_options();
    }

    /// The settings are open: are these programs still there, and new enough?
    pub fn look_at_status(&self) {
        self.player.mpv().ask("mpv-version");
        self.player.mpv().ask("ffmpeg-version");
        self.look_for_tools();
        self.show_options();
    }
}

/// Tells ffmpeg to end well.
fn finish(mut input: ChildStdin) {
    let _ = input.write_all(b"q").and_then(|()| input.flush());
}

fn follow_stream(mut child: Child) -> Saving {
    let input = child.stdin.take();
    let mut progress = live::Progress::default();
    follow(child, input, |_| true, move |line| progress.hear(line))
}

fn follow_video(child: Child) -> Saving {
    let percent = |line: &str| Some(line.strip_prefix("EXO ")?.trim().to_string());
    follow(child, None, |line| line.starts_with("ERROR"), percent)
}

/// Reads what a program tells until it ends. `told`: how far it is; `is_reason`: this line says why it failed.
fn follow(
    mut child: Child,
    input: Option<ChildStdin>,
    is_reason: fn(&str) -> bool,
    mut told: impl FnMut(&str) -> Option<String> + Send + 'static,
) -> Saving {
    let (send, news) = channel();
    let (out, errors) = (child.stdout.take(), child.stderr.take());
    let child = Arc::new(Mutex::new(child));
    let ended = child.clone();
    std::thread::spawn(move || {
        // (Both at once: a full pipe would stop it.)
        let reason = std::thread::spawn(move || {
            let lines =
                errors.into_iter().flat_map(|errors| BufReader::new(errors).lines().map_while(Result::ok));
            lines.filter(|line| is_reason(line)).last().unwrap_or_default()
        });
        for line in out.into_iter().flat_map(|out| BufReader::new(out).lines().map_while(Result::ok)) {
            if let Some(text) = told(&line) {
                let _ = send.send(Ok(text));
            }
        }
        let reason = reason.join().unwrap_or_default();
        let good = ended.lock().is_ok_and(|mut child| child.wait().is_ok_and(|status| status.success()));
        let _ = send.send(Err(if good { Ok(()) } else { Err(reason) }));
    });
    Saving { child, input, news }
}
