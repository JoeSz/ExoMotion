//! The window of the recorder. The work is done by its plugin (plugins/recorder), a program of its own.
use super::App;
use crate::hotkey::HotKey;
#[cfg(windows)]
use crate::load_mpv;
use crate::player::clock;
use crate::plugins::{Worker, RECORDER};
use crate::talk_recorder::{Answer, Camera, Heard, Microphone, Order, Sound, Source, Start};
use crate::{AppIcons, RecorderWindow, Words};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(windows)]
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// In the order of the window, in seconds.
const COUNTDOWNS: [i32; 4] = [0, 3, 5, 10];
/// In the order of the window, in minutes.
const MINUTES: [i32; 6] = [1, 2, 5, 10, 15, 30];
/// Starts and stops from everywhere.
const HOT_KEY: &str = "Ctrl+Shift+F9";
/// Saves the last minutes from everywhere.
const SAVE_KEY: &str = "Ctrl+Shift+F10";

/// "A part of the screen" before one was chosen.
const NO_AREA: Source = Source::Area { handle: 0, x: 0, y: 0, width: 0, height: 0 };

/// One recording, as far as its plugin has told.
#[derive(Default)]
struct Now {
    seconds: f64,
    bytes: u64,
    lost: u64,
    silent: Vec<String>,
    stopping: bool,
    paused: bool,
    /// Not 0: only the last minutes are kept.
    keeps: i32,
    saving: bool,
}

#[derive(Default)]
pub struct Recorder {
    pub window: RefCell<Option<RecorderWindow>>,
    /// The plugin, once it was needed.
    worker: RefCell<Option<Worker<Answer>>>,
    found: RefCell<Vec<Source>>,
    names: RefCell<Vec<String>>,
    microphones: RefCell<Vec<Microphone>>,
    cameras: RefCell<Vec<Camera>>,
    /// The camera is seen in its small window.
    camera_shown: Cell<bool>,
    /// The best way on this computer; it is looked for once.
    way: RefCell<Option<(String, String)>>,
    looking: Cell<bool>,
    loading: RefCell<Option<Receiver<Result<(), String>>>>,
    now: RefCell<Option<Now>>,
    /// Then it begins.
    begins: Cell<Option<Instant>>,
    /// The user is choosing a part of the screen.
    choosing: Cell<bool>,
    /// How high the window should be for what it shows; it follows when this changes.
    height: Cell<f32>,
    last: RefCell<Option<PathBuf>>,
    hot_key: RefCell<Option<(HotKey, Receiver<()>)>>,
    /// Only while the last minutes are kept.
    save_key: RefCell<Option<(HotKey, Receiver<()>)>>,
}

/// ffmpeg: loaded by the button, beside this program, or that of the system.
fn ffmpeg() -> Option<PathBuf> {
    #[cfg(windows)]
    let loaded = load_mpv::ffmpeg_folder().map(|folder| folder.join("ffmpeg.exe"));
    #[cfg(not(windows))]
    let loaded: Option<PathBuf> = None;
    loaded.filter(|place| place.is_file()).or_else(|| crate::web::find("ffmpeg"))
}

/// "2026-12-26 19.45.10": the name of a recording.
fn name_of_now() -> String {
    #[cfg(windows)]
    {
        // SAFETY: a plain call that fills the numbers.
        let now = unsafe {
            let mut now = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now);
            now
        };
        let (day, time) = ((now.wYear, now.wMonth, now.wDay), (now.wHour, now.wMinute, now.wSecond));
        format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", day.0, day.1, day.2, time.0, time.1, time.2)
    }
    #[cfg(not(windows))]
    {
        // (The program of the system knows the time zone.)
        let told = std::process::Command::new("date").arg("+%Y-%m-%d %H.%M.%S").output();
        let told =
            told.map(|told| String::from_utf8_lossy(&told.stdout).trim().to_string()).unwrap_or_default();
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        if told.is_empty() {
            since.unwrap_or_default().as_secs().to_string()
        } else {
            told
        }
    }
}

fn folder() -> PathBuf {
    let dirs = directories::UserDirs::new();
    let videos = dirs.map(|dirs| dirs.video_dir().unwrap_or(dirs.home_dir()).to_path_buf());
    videos.unwrap_or_else(std::env::temp_dir).join("ExoMotion")
}

fn list(names: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(names.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

impl App {
    /// Tells the plugin something; it is started with the first word.
    fn tell_recorder(&self, order: &Order) -> Result<(), String> {
        let mut worker = self.recorder.worker.borrow_mut();
        if worker.is_none() {
            let plugin = self.plugin(RECORDER).ok_or("plugins/recorder")?;
            *worker = Some(Worker::start(&plugin.path()?)?);
        }
        let good = worker.as_mut().is_some_and(|worker| worker.say(order));
        good.then_some(()).ok_or_else(|| "the plugin has ended".into())
    }

    /// The key for everywhere, as long as the plugin is switched on.
    pub fn start_hot_key(&self) {
        if self.plugin(RECORDER).is_none() {
            return drop(self.recorder.hot_key.take());
        }
        if self.recorder.hot_key.borrow().is_some() {
            return;
        }
        let (send, pressed) = channel();
        match HotKey::start(HOT_KEY, send) {
            Some(key) => drop(self.recorder.hot_key.replace(Some((key, pressed)))),
            None => eprintln!("exomotion: {HOT_KEY} belongs to another program"),
        }
    }

    pub fn show_recorder(self: &Rc<App>) {
        if self.recorder.window.borrow().is_none() {
            let window = match RecorderWindow::new() {
                Ok(window) => window,
                Err(err) => return eprintln!("exomotion: recorder: {err}"),
            };
            self.connect_recorder(&window);
            let settings = self.settings.borrow();
            super::skins::dress_all_parts(&window);
            window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
            let recorder = &settings.recorder;
            window.set_with_computer(recorder.computer);
            window.set_with_microphone(recorder.microphone);
            window.set_pointer(recorder.pointer);
            window.set_only_program(recorder.only_program);
            window.set_clicks(recorder.clicks);
            window.set_mp4(recorder.mp4);
            let countdown = COUNTDOWNS.iter().position(|seconds| *seconds == recorder.countdown);
            window.set_countdown(countdown.unwrap_or(0) as i32);
            let minutes = MINUTES.iter().position(|minutes| *minutes == recorder.keep);
            window.set_keep(minutes.unwrap_or(2) as i32);
            window.set_is_linux(cfg!(target_os = "linux"));
            window.set_quality(recorder.quality);
            window.set_fps(i32::from(recorder.fps > 30));
            if self.recorder.hot_key.borrow().is_some() {
                window.set_hot_key(HOT_KEY.into());
            }
            drop(settings);
            self.recorder.window.replace(Some(window));
        }
        self.look_for_sources();
        if let Some(window) = &*self.recorder.window.borrow() {
            let _ = window.show();
            #[cfg(windows)]
            crate::picture::hide_from_recordings(window.window());
        }
    }

    fn connect_recorder(self: &Rc<App>, window: &RecorderWindow) {
        let app = self.clone();
        window.on_record(move || app.start_recording(false));
        let app = self.clone();
        window.on_keep_last(move || app.start_recording(true));
        let app = self.clone();
        window.on_save_last(move || app.save_last());
        let app = self.clone();
        window.on_stop(move || app.stop_recording());
        let app = self.clone();
        window.on_pause(move || app.pause_recording());
        let app = self.clone();
        window.on_source_chosen(move || app.source_chosen(true));
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_camera_changed(move || {
            if let Some(window) = weak.upgrade() {
                app.camera_changed(&window);
            }
        });
        let app = self.clone();
        window.on_look_again(move || app.look_for_sources());
        let app = self.clone();
        window.on_load_ffmpeg(move || app.load_ffmpeg());
        let app = self.clone();
        window.on_play_last(move || {
            let last = app.recorder.last.borrow().clone();
            if let Some(last) = last {
                app.open(vec![last.to_string_lossy().into_owned()]);
            }
        });
        window.on_show_folder(|| {
            let folder = folder();
            let _ = std::fs::create_dir_all(&folder);
            super::plugins::open_folder(&folder);
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                app.camera_off(&window);
                let _ = window.hide();
            }
        });
        // Closed while it records: it goes on, but it has to be seen.
        let (app, weak) = (self.clone(), window.as_weak());
        window.window().on_close_requested(move || {
            if app.recorder.now.borrow().is_none() {
                if let Some(window) = weak.upgrade() {
                    app.camera_off(&window);
                }
                return slint::CloseRequestResponse::HideWindow;
            }
            if let Some(window) = weak.upgrade() {
                window.window().set_minimized(true);
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    }

    /// The answers come later, see `hear_recorder`.
    fn look_for_sources(&self) {
        self.recorder.found.borrow_mut().clear();
        self.recorder.names.borrow_mut().clear();
        self.recorder.microphones.borrow_mut().clear();
        let told = self
            .tell_recorder(&Order::Sources { without: std::process::id() })
            .and_then(|()| self.tell_recorder(&Order::Microphones));
        self.look_for_cameras();
        if let (Err(reason), Some(window), Some(main)) =
            (told, &*self.recorder.window.borrow(), self.window.upgrade())
        {
            window.set_message(main.global::<Words>().invoke_not_recorded(reason.into()));
        }
    }

    /// (It is ffmpeg that knows them.)
    fn look_for_cameras(&self) {
        if let Some(ffmpeg) = ffmpeg() {
            let _ = self.tell_recorder(&Order::Cameras { ffmpeg: ffmpeg.to_string_lossy().into() });
        }
    }

    /// Shows the small window of the camera, moves it to what is recorded, or takes it away.
    fn camera_changed(&self, window: &RecorderWindow) {
        let recorder = &self.recorder;
        let source = recorder.found.borrow().get(window.get_source().max(0) as usize).cloned();
        let id = recorder.cameras.borrow().get(window.get_camera().max(0) as usize).map(|one| one.id.clone());
        let inside = source.filter(|source| {
            let fits = matches!(source, Source::Screen { .. } | Source::Area { .. });
            window.get_with_camera() && fits && *source != NO_AREA
        });
        if let (Some(inside), Some(id), Some(ffmpeg)) = (inside, id, ffmpeg()) {
            self.settings.borrow_mut().recorder.camera_id = id.clone();
            let order = Order::ShowCamera { ffmpeg: ffmpeg.to_string_lossy().into(), id, inside };
            recorder.camera_shown.set(self.tell_recorder(&order).is_ok());
        } else if recorder.camera_shown.replace(false) {
            let _ = self.tell_recorder(&Order::HideCamera);
        }
    }

    /// The window of the recorder is closed: nobody would know any more why the camera is on.
    fn camera_off(&self, window: &RecorderWindow) {
        window.set_with_camera(false);
        self.camera_changed(window);
    }

    /// Is ffmpeg there, and which way is the best one? Some seconds.
    fn prepare_recorder(&self) {
        let recorder = &self.recorder;
        if recorder.way.borrow().is_some() || recorder.looking.get() || recorder.loading.borrow().is_some() {
            return;
        }
        let source = recorder.found.borrow().first().cloned();
        if let (Some(ffmpeg), Some(source)) = (ffmpeg(), source) {
            let order = Order::FindWay { ffmpeg: ffmpeg.to_string_lossy().into(), source };
            recorder.looking.set(self.tell_recorder(&order).is_ok());
        }
    }

    #[cfg(not(windows))]
    fn load_ffmpeg(self: &Rc<App>) {
        let app = self.clone();
        super::setup::offer(
            &[crate::setup::Thing::Ffmpeg],
            super::setup::Reason::Recording,
            true,
            move || {
                app.look_for_sources();
            },
        );
    }

    #[cfg(windows)]
    fn load_ffmpeg(&self) {
        let borrowed = self.recorder.window.borrow();
        let Some(window) = &*borrowed else { return };
        let (send, loading) = channel();
        let weak = window.as_weak();
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(-1);
            let report = |share: f32| {
                let percent = (share * 100.0) as i32;
                if last.replace(percent) != percent {
                    let _ = weak.upgrade_in_event_loop(move |window| window.set_loaded(share));
                }
            };
            send.send(load_mpv::load_ffmpeg(&report, &AtomicBool::new(false)))
        });
        window.set_message("".into());
        window.set_loaded(0.0);
        self.recorder.loading.replace(Some(loading));
    }

    /// Which source is chosen now: what the window offers for it. `by_hand`: the user has just chosen it.
    fn source_chosen(&self, by_hand: bool) {
        let borrowed = self.recorder.window.borrow();
        let Some(window) = &*borrowed else { return };
        let chosen = self.recorder.found.borrow().get(window.get_source().max(0) as usize).cloned();
        window.set_is_window(matches!(chosen, Some(Source::Window { .. })));
        window.set_is_camera(matches!(chosen, Some(Source::Camera { .. })));
        self.camera_changed(window);
        if by_hand && matches!(chosen, Some(Source::Area { .. })) {
            // The window of the recorder would lie in the way.
            let _ = window.hide();
            self.recorder.choosing.set(self.tell_recorder(&Order::SelectArea).is_ok());
        }
    }

    /// The part of the screen that was chosen; `None`: none.
    fn area_chosen(&self, window: &RecorderWindow, words: &Words, area: Option<Source>) {
        self.recorder.choosing.set(false);
        let is_area = |source: &Source| matches!(source, Source::Area { .. });
        let place = self.recorder.found.borrow().iter().position(is_area);
        let before = place.map(|place| self.recorder.found.borrow()[place].clone());
        if let (Some(place), Some(Source::Area { width, height, .. })) = (place, &area) {
            let name = words.invoke_area_of(format!("{width} × {height}").into());
            self.recorder.names.borrow_mut()[place] = name.into();
            self.recorder.found.borrow_mut().splice(place..=place, area);
            window.set_sources(list(self.recorder.names.borrow().clone()));
            window.set_source(place as i32);
        } else if before.is_none_or(|before| before == NO_AREA) {
            window.set_source(0);
        }
        self.source_chosen(false);
        let _ = window.show();
        #[cfg(windows)]
        crate::picture::hide_from_recordings(window.window());
    }

    fn pause_recording(&self) {
        let mut now = self.recorder.now.borrow_mut();
        if let Some(now) = now.as_mut().filter(|now| !now.stopping) {
            let _ = self.tell_recorder(if now.paused { &Order::GoOn } else { &Order::Pause });
        }
    }

    /// The button, or the key: with a countdown it begins a little later. `keeps`: only the last minutes, and at once.
    fn start_recording(&self, keeps: bool) {
        let recorder = &self.recorder;
        let borrowed = recorder.window.borrow();
        let Some(window) = &*borrowed else { return };
        let chosen = recorder.found.borrow().get(window.get_source().max(0) as usize).cloned();
        if chosen.is_none() || recorder.way.borrow().is_none() || recorder.now.borrow().is_some() {
            return;
        }
        if chosen == Some(NO_AREA) {
            drop(borrowed);
            return self.source_chosen(true);
        }
        if keeps {
            let minutes = MINUTES.get(window.get_keep().max(0) as usize).copied().unwrap_or(5);
            drop(borrowed);
            return self.begin_recording(minutes);
        }
        let seconds = COUNTDOWNS.get(window.get_countdown().max(0) as usize).copied().unwrap_or(0);
        recorder.begins.set(Some(Instant::now() + Duration::from_secs(seconds as u64)));
        window.set_message("".into());
    }

    /// The last minutes into a file.
    fn save_last(&self) {
        let mut now = self.recorder.now.borrow_mut();
        if let Some(now) = now.as_mut().filter(|now| now.keeps > 0 && !now.saving && !now.stopping) {
            let folder = folder();
            let _ = std::fs::create_dir_all(&folder);
            let path = folder.join(format!("{}.mkv", name_of_now())).to_string_lossy().into();
            now.saving = self.tell_recorder(&Order::Save { path }).is_ok();
        }
    }

    /// `keeps`: 0, or so many of the last minutes.
    fn begin_recording(&self, keeps: i32) {
        let recorder = &self.recorder;
        let borrowed = recorder.window.borrow();
        let (Some(window), Some(main)) = (&*borrowed, self.window.upgrade()) else { return };
        let (words, way) = (main.global::<Words>(), recorder.way.borrow().clone());
        let source = recorder.found.borrow().get(window.get_source().max(0) as usize).cloned();
        let (Some(ffmpeg), Some((way, coder)), Some(source)) = (ffmpeg(), way, source) else { return };
        if recorder.now.borrow().is_some() {
            return;
        }
        let mut settings = self.settings.borrow_mut();
        let wanted = &mut settings.recorder;
        (wanted.computer, wanted.microphone) = (window.get_with_computer(), window.get_with_microphone());
        (wanted.pointer, wanted.quality) = (window.get_pointer(), window.get_quality());
        (wanted.clicks, wanted.mp4) = (window.get_clicks(), window.get_mp4());
        wanted.only_program = window.get_only_program();
        wanted.countdown = COUNTDOWNS.get(window.get_countdown().max(0) as usize).copied().unwrap_or(0);
        wanted.keep = MINUTES.get(window.get_keep().max(0) as usize).copied().unwrap_or(5);
        wanted.fps = if window.get_fps() > 0 { 60 } else { 30 };
        let microphone = recorder.microphones.borrow().get(window.get_microphone().max(0) as usize).cloned();
        wanted.microphone_id = microphone.map(|microphone| microphone.id).unwrap_or_default();
        let wanted = wanted.clone();
        settings.save();
        drop(settings);
        let folder = folder();
        let target = folder.join(format!("{}.mkv", name_of_now()));
        let mut sounds = Vec::new();
        if wanted.computer {
            sounds.push(match source {
                Source::Window { process, .. } if wanted.only_program => {
                    Sound { name: words.invoke_track_program().into(), from: Heard::Program { process } }
                }
                _ => Sound { name: words.invoke_track_computer().into(), from: Heard::Computer },
            });
        }
        if wanted.microphone {
            let from = Heard::Microphone { id: wanted.microphone_id };
            sounds.push(Sound { name: words.invoke_track_microphone().into(), from });
        }
        let covers = matches!(source, Source::Screen { .. } | Source::Area { .. } | Source::Portal);
        let order = Order::Start(Start {
            ffmpeg: ffmpeg.to_string_lossy().into(),
            way,
            coder,
            source,
            sounds,
            pointer: wanted.pointer,
            clicks: wanted.clicks,
            fps: wanted.fps,
            quality: wanted.quality,
            mp4: wanted.mp4,
            path: target.to_string_lossy().into(),
            keep: keeps as u32,
        });
        let started = std::fs::create_dir_all(&folder).map_err(|err| err.to_string());
        match started.and_then(|()| self.tell_recorder(&order)) {
            Ok(()) => {
                window.set_message("".into());
                recorder.now.replace(Some(Now { keeps, ..Now::default() }));
                // X11 has no way to keep a window out of a recording: its title in the task bar tells that it runs.
                if cfg!(target_os = "linux") && covers {
                    window.window().set_minimized(true);
                }
                if keeps == 0 {
                    recorder.last.replace(Some(target));
                    return;
                }
                let (send, pressed) = channel();
                let key = HotKey::start(SAVE_KEY, send);
                window.set_save_key(if key.is_some() { SAVE_KEY } else { "" }.into());
                recorder.save_key.replace(key.map(|key| (key, pressed)));
            }
            Err(err) => window.set_message(words.invoke_not_recorded(err.into())),
        }
    }

    fn stop_recording(&self) {
        // (Still counting: then it does not begin at all.)
        self.recorder.begins.set(None);
        if let Some(now) = &mut *self.recorder.now.borrow_mut() {
            now.stopping = self.tell_recorder(&Order::Stop).is_ok();
        }
    }

    /// What the plugin has said meanwhile.
    fn hear_recorder(self: &Rc<App>, window: &RecorderWindow, words: &Words) {
        let recorder = &self.recorder;
        loop {
            let heard = match &*recorder.worker.borrow() {
                Some(worker) => worker.hear(),
                None => return,
            };
            let answer = match heard {
                Ok(Some(answer)) => answer,
                Ok(None) => return,
                Err(()) => {
                    // It has ended by itself. (What it has written can be played.)
                    recorder.worker.replace(None);
                    recorder.looking.set(false);
                    if recorder.now.take().is_some() {
                        window.set_message(words.invoke_not_recorded("the plugin has ended".into()));
                    }
                    return;
                }
            };
            match answer {
                Answer::Sources { sources } => {
                    let (mut found, mut names, mut screens) = (Vec::new(), Vec::new(), 0);
                    for listed in sources {
                        let is_screen = matches!(listed.source, Source::Screen { .. });
                        screens += i32::from(is_screen);
                        names.push(if listed.source == Source::Portal {
                            words.invoke_portal().into()
                        } else if is_screen {
                            words.invoke_screen(screens, listed.name.into()).into()
                        } else {
                            listed.name
                        });
                        found.push(listed.source);
                    }
                    // (The screens come first.) Then a part of one.
                    if screens > 0 {
                        found.insert(screens as usize, NO_AREA);
                        names.insert(screens as usize, words.invoke_area().into());
                    }
                    window.set_sources(list(names.clone()));
                    window.set_source(0);
                    recorder.found.replace(found);
                    recorder.names.replace(names);
                    self.source_chosen(false);
                    self.prepare_recorder();
                }
                Answer::Microphones { microphones } => {
                    let wanted = self.settings.borrow().recorder.microphone_id.clone();
                    let place = microphones.iter().position(|microphone| microphone.id == wanted);
                    window.set_microphones(list(microphones.iter().map(|one| one.name.clone())));
                    window.set_microphone(place.unwrap_or(0) as i32);
                    recorder.microphones.replace(microphones);
                }
                Answer::Cameras { cameras } => {
                    // Behind everything else; what is chosen stays chosen.
                    let chosen = window.get_source();
                    let mut found = recorder.found.borrow_mut();
                    let mut names = recorder.names.borrow_mut();
                    names.truncate(found.len());
                    for camera in &cameras {
                        found.push(Source::Camera { id: camera.id.clone() });
                        names.push(words.invoke_only_camera(camera.name.clone().into()).into());
                    }
                    window.set_sources(list(names.clone()));
                    window.set_source(chosen);
                    let wanted = self.settings.borrow().recorder.camera_id.clone();
                    let place = cameras.iter().position(|camera| camera.id == wanted);
                    window.set_cameras(list(cameras.iter().map(|one| one.name.clone())));
                    window.set_camera(place.unwrap_or(0) as i32);
                    recorder.cameras.replace(cameras);
                }
                Answer::NoCamera { reason } => {
                    recorder.camera_shown.set(false);
                    window.set_with_camera(false);
                    window.set_message(words.invoke_no_camera(reason.into()));
                }
                Answer::Way { way, coder } => {
                    recorder.looking.set(false);
                    window.set_way(format!("{}, {}", name_of_way(&way), name_of_coder(&coder)).into());
                    recorder.way.replace(Some((way, coder)));
                }
                Answer::NoWay => {
                    recorder.looking.set(false);
                    window.set_message(words.invoke_no_way());
                }
                Answer::Area { source } => self.area_chosen(window, words, Some(source)),
                Answer::NoArea => self.area_chosen(window, words, None),
                Answer::Progress { seconds, bytes, lost } => {
                    if let Some(now) = &mut *recorder.now.borrow_mut() {
                        (now.seconds, now.bytes, now.lost) = (seconds, bytes, lost);
                    }
                }
                Answer::Paused | Answer::GoesOn => {
                    if let Some(now) = &mut *recorder.now.borrow_mut() {
                        now.paused = answer == Answer::Paused;
                    }
                }
                Answer::Silent { text } => {
                    if let Some(now) = &mut *recorder.now.borrow_mut() {
                        now.silent.push(text);
                        window.set_message(words.invoke_silent(now.silent.join("; ").into()));
                    }
                }
                Answer::Recorded { path } => {
                    recorder.now.replace(None);
                    show_again(window);
                    window.set_message(words.invoke_recorded(path.clone().into()));
                    // (It may have become a .mp4.)
                    recorder.last.replace(Some(path.into()));
                    window.set_has_last(true);
                }
                Answer::Saved { path } => {
                    if let Some(now) = &mut *recorder.now.borrow_mut() {
                        now.saving = false;
                    }
                    window.set_message(words.invoke_recorded(path.clone().into()));
                    recorder.last.replace(Some(path.into()));
                    window.set_has_last(true);
                }
                Answer::NotSaved { reason } => {
                    if let Some(now) = &mut *recorder.now.borrow_mut() {
                        now.saving = false;
                    }
                    window.set_message(words.invoke_not_recorded(reason.into()));
                }
                Answer::Ended => {
                    drop(recorder.now.take());
                    show_again(window);
                }
                Answer::Failed { reason } => {
                    recorder.now.replace(None);
                    recorder.looking.set(false);
                    show_again(window);
                    if cfg!(target_os = "linux") && reason.starts_with("GStreamer") {
                        let app = self.clone();
                        let gstreamer = [crate::setup::Thing::GStreamer];
                        super::setup::offer(&gstreamer, super::setup::Reason::Wayland, false, move || {
                            app.look_for_sources();
                        });
                    }
                    window.set_message(words.invoke_not_recorded(reason.into()));
                }
            }
        }
    }

    /// Ten times a second.
    pub fn watch_recorder(self: &Rc<App>) {
        let recorder = &self.recorder;
        let pressed =
            recorder.hot_key.borrow().as_ref().is_some_and(|(_, pressed)| pressed.try_iter().count() > 0);
        if pressed {
            self.let_go();
            self.hot_key_pressed();
        }
        let wants_save =
            recorder.save_key.borrow().as_ref().is_some_and(|(_, pressed)| pressed.try_iter().count() > 0);
        if wants_save {
            self.let_go();
            self.save_last();
        }
        let borrowed = recorder.window.borrow();
        let (Some(window), Some(main)) = (&*borrowed, self.window.upgrade()) else { return };
        let words = main.global::<Words>();
        self.hear_recorder(window, &words);
        let loaded = recorder.loading.borrow().as_ref().and_then(|loading| loading.try_recv().ok());
        if let Some(loaded) = loaded {
            recorder.loading.replace(None);
            match loaded {
                Ok(()) => {
                    self.look_for_cameras();
                    self.prepare_recorder();
                }
                Err(reason) => window.set_message(words.invoke_ffmpeg_failed(reason.into())),
            }
        }
        let waits = recorder.looking.get() || recorder.found.borrow().is_empty();
        let mut state = match (recorder.loading.borrow().is_some(), recorder.way.borrow().is_some()) {
            (true, _) => 5,
            (false, true) => 0,
            (false, false) if waits => 1,
            (false, false) => 4,
        };
        if let Some(now) = &*recorder.now.borrow() {
            window.set_time(clock(now.seconds).into());
            let mut size = format!("{:.1} MB", now.bytes as f64 / 1e6);
            if now.lost > 0 {
                size = format!("{size}, {}", words.invoke_dropped(now.lost as i32));
            }
            window.set_size(size.into());
            window.set_keeps(now.keeps);
            window.set_saving(now.saving);
            state = if now.stopping {
                3
            } else if now.keeps > 0 {
                8
            } else if now.paused {
                7
            } else {
                2
            };
        }
        if recorder.now.borrow().is_none() {
            // (The key is free for other programs again.)
            drop(recorder.save_key.take());
        }
        if let Some(begins) = recorder.begins.get() {
            let left = begins.saturating_duration_since(Instant::now());
            state = 6;
            window.set_time((left.as_secs_f32().ceil() as i32).to_string().into());
            if left.is_zero() {
                recorder.begins.set(None);
                self.begin_recording(0);
                state = 2;
            }
        }
        window.set_state(state);
        // While it records there is less to show. (Else the user may make it as large as they like.)
        let height = window.get_wanted_height();
        if recorder.height.replace(height) != height {
            let size = window.window().size().to_logical(window.window().scale_factor());
            window.window().set_size(slint::LogicalSize::new(size.width, height));
        }
    }

    /// X11: while the key for everywhere is held, no window hears that Ctrl and Shift are let go. They would count as held until they are
    /// pressed once more, and every other key would mean something else.
    fn let_go(&self) {
        if !cfg!(target_os = "linux") {
            return;
        }
        use slint::platform::{Key, WindowEvent};
        let tell = |window: &slint::Window| {
            for key in [Key::Shift, Key::Control, Key::Alt] {
                window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
            }
        };
        if let Some(window) = self.window.upgrade() {
            tell(window.window());
        }
        if let Some(window) = &*self.recorder.window.borrow() {
            tell(window.window());
        }
    }

    fn hot_key_pressed(self: &Rc<App>) {
        // (The last minutes are not given up by mistake.)
        if self.recorder.now.borrow().as_ref().is_some_and(|now| now.keeps > 0) {
            return;
        }
        if self.recorder.now.borrow().is_some() || self.recorder.begins.get().is_some() {
            return self.stop_recording();
        }
        if self.recorder.choosing.get() {
            return;
        }
        if self.recorder.window.borrow().is_none() {
            self.show_recorder();
        }
        if self.recorder.way.borrow().is_some() {
            self.start_recording(false);
        }
    }

    /// The program ends. A recording is finished by the plugin, which goes on alone until then.
    pub fn end_recorder(&self) {
        drop(self.recorder.worker.take());
        drop(self.recorder.hot_key.take());
        drop(self.recorder.save_key.take());
    }
}

/// It was out of the way while it recorded (Linux).
fn show_again(window: &RecorderWindow) {
    if cfg!(target_os = "linux") && window.window().is_minimized() {
        window.window().set_minimized(false);
    }
}

fn name_of_way(way: &str) -> &str {
    match way {
        "capture" => "Windows.Graphics.Capture",
        "gdi" => "GDI",
        "x11" => "X11",
        "portal" => "PipeWire",
        other => other,
    }
}

fn name_of_coder(coder: &str) -> &str {
    match coder {
        "nvenc-on-card" | "nvenc" => "H.264 (NVIDIA)",
        "amf-on-card" | "amf" => "H.264 (AMD)",
        "qsv" => "H.264 (Intel)",
        "media-foundation" => "H.264 (Media Foundation)",
        "vaapi" => "H.264 (VAAPI)",
        "x264" => "H.264 (x264)",
        other => other,
    }
}
