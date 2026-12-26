//! The window of the recorder and the recording. (Until now only for Windows.)
use super::App;
use crate::load_mpv;
use crate::player::clock;
use crate::recorder::hotkey::HotKey;
use crate::recorder::plan::{Coder, Source, Way, Wishes};
use crate::recorder::sound::{microphones, From};
use crate::recorder::{ffmpeg, find_way, sources, Recording};
use crate::{AppIcons, RecorderWindow, Words};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};

/// Starts and stops from everywhere.
const HOT_KEY: &str = "Ctrl+Shift+F9";

#[derive(Default)]
pub struct Recorder {
    window: RefCell<Option<RecorderWindow>>,
    found: RefCell<Vec<Source>>,
    microphones: RefCell<Vec<(String, String)>>,
    /// The best way on this computer; it is looked for once.
    way: RefCell<Option<(Way, Coder)>>,
    looking: RefCell<Option<Receiver<Option<(Way, Coder)>>>>,
    loading: RefCell<Option<Receiver<Result<(), String>>>>,
    now: RefCell<Option<Recording>>,
    last: RefCell<Option<PathBuf>>,
    hot_key: RefCell<Option<(HotKey, Receiver<()>)>>,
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
    /// The key for everywhere, from the start of the program on.
    pub fn start_hot_key(&self) {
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
            window.invoke_use_colours(settings.appearance);
            window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
            let recorder = &settings.recorder;
            window.set_with_computer(recorder.computer);
            window.set_with_microphone(recorder.microphone);
            window.set_pointer(recorder.pointer);
            window.set_quality(recorder.quality);
            window.set_fps(i32::from(recorder.fps > 30));
            if self.recorder.hot_key.borrow().is_some() {
                window.set_hot_key(HOT_KEY.into());
            }
            drop(settings);
            self.recorder.window.replace(Some(window));
        }
        self.look_for_sources();
        self.prepare_recorder();
        if let Some(window) = &*self.recorder.window.borrow() {
            let _ = window.show();
            crate::picture::hide_from_recordings(window.window());
        }
    }

    fn connect_recorder(self: &Rc<App>, window: &RecorderWindow) {
        let app = self.clone();
        window.on_record(move || app.start_recording());
        let app = self.clone();
        window.on_stop(move || app.stop_recording());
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
            let _ = std::process::Command::new("explorer.exe").arg(folder).spawn();
        });
        let weak = window.as_weak();
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });
        // Closed while it records: it goes on, but it has to be seen.
        let (app, weak) = (self.clone(), window.as_weak());
        window.window().on_close_requested(move || {
            if app.recorder.now.borrow().is_none() {
                return slint::CloseRequestResponse::HideWindow;
            }
            if let Some(window) = weak.upgrade() {
                window.window().set_minimized(true);
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    }

    fn look_for_sources(&self) {
        let borrowed = self.recorder.window.borrow();
        let (Some(window), Some(main)) = (&*borrowed, self.window.upgrade()) else { return };
        let (words, screens, windows) = (main.global::<Words>(), sources::screens(), sources::windows());
        let mut names = Vec::new();
        for (number, screen) in screens.iter().enumerate() {
            names.push(words.invoke_screen(number as i32 + 1, screen.name.as_str().into()).to_string());
        }
        names.extend(windows.iter().map(|window| window.name.clone()));
        self.recorder.found.replace(screens.into_iter().chain(windows).map(|found| found.source).collect());
        window.set_sources(list(names));
        window.set_source(0);
        let all = microphones();
        let wanted = self.settings.borrow().recorder.microphone_id.clone();
        let place = all.iter().position(|(id, _)| *id == wanted).unwrap_or(0);
        window.set_microphones(list(all.iter().map(|(_, name)| name.clone())));
        window.set_microphone(place as i32);
        self.recorder.microphones.replace(all);
    }

    /// Is ffmpeg there, and which way is the best one? Some seconds, beside.
    fn prepare_recorder(&self) {
        let recorder = &self.recorder;
        if recorder.way.borrow().is_some()
            || recorder.looking.borrow().is_some()
            || recorder.loading.borrow().is_some()
        {
            return;
        }
        let source = recorder.found.borrow().first().cloned();
        if let (Some(ffmpeg), Some(source)) = (ffmpeg(), source) {
            let (send, looking) = channel();
            std::thread::spawn(move || send.send(find_way(&ffmpeg, &source)));
            recorder.looking.replace(Some(looking));
        }
    }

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

    fn start_recording(&self) {
        let recorder = &self.recorder;
        let borrowed = recorder.window.borrow();
        let (Some(window), Some(main)) = (&*borrowed, self.window.upgrade()) else { return };
        let (words, way) = (main.global::<Words>(), *recorder.way.borrow());
        let source = recorder.found.borrow().get(window.get_source().max(0) as usize).cloned();
        let (Some(ffmpeg), Some(way), Some(source)) = (ffmpeg(), way, source) else { return };
        if recorder.now.borrow().is_some() {
            return;
        }
        let mut settings = self.settings.borrow_mut();
        let wanted = &mut settings.recorder;
        (wanted.computer, wanted.microphone) = (window.get_with_computer(), window.get_with_microphone());
        (wanted.pointer, wanted.quality) = (window.get_pointer(), window.get_quality());
        wanted.fps = if window.get_fps() > 0 { 60 } else { 30 };
        let microphone = recorder.microphones.borrow().get(window.get_microphone().max(0) as usize).cloned();
        wanted.microphone_id = microphone.map(|(id, _)| id).unwrap_or_default();
        let wanted = wanted.clone();
        settings.save();
        drop(settings);
        let mut sounds = Vec::new();
        if wanted.computer {
            sounds.push((words.invoke_track_computer().to_string(), From::Computer));
        }
        if wanted.microphone {
            let id = Some(wanted.microphone_id.clone()).filter(|id| !id.is_empty());
            sounds.push((words.invoke_track_microphone().to_string(), From::Microphone(id)));
        }
        let folder = folder();
        let target = folder.join(format!("{}.mkv", crate::recorder::name_of_now()));
        let wishes = Wishes {
            source,
            pointer: wanted.pointer,
            fps: wanted.fps,
            quality: wanted.quality,
            tracks: Vec::new(),
            target,
        };
        let started = std::fs::create_dir_all(&folder)
            .map_err(|err| err.to_string())
            .and_then(|()| Recording::start(&ffmpeg, way, wishes, sounds));
        match started {
            Ok(recording) => {
                window.set_message("".into());
                recorder.now.replace(Some(recording));
            }
            Err(err) => window.set_message(words.invoke_not_recorded(err.into())),
        }
    }

    fn stop_recording(&self) {
        if let Some(recording) = &mut *self.recorder.now.borrow_mut() {
            recording.stop();
        }
    }

    /// Ten times a second.
    pub fn watch_recorder(self: &Rc<App>) {
        let recorder = &self.recorder;
        let pressed =
            recorder.hot_key.borrow().as_ref().is_some_and(|(_, pressed)| pressed.try_iter().count() > 0);
        if pressed {
            self.hot_key_pressed();
        }
        let borrowed = recorder.window.borrow();
        let (Some(window), Some(main)) = (&*borrowed, self.window.upgrade()) else { return };
        let words = main.global::<Words>();
        let found = recorder.looking.borrow().as_ref().and_then(|looking| looking.try_recv().ok());
        if let Some(found) = found {
            recorder.looking.replace(None);
            if let Some((way, coder)) = found {
                window.set_way(format!("{}, {}", name_of_way(way), name_of_coder(coder)).into());
            } else {
                window.set_message(words.invoke_no_way());
            }
            recorder.way.replace(found);
        }
        let loaded = recorder.loading.borrow().as_ref().and_then(|loading| loading.try_recv().ok());
        if let Some(loaded) = loaded {
            recorder.loading.replace(None);
            match loaded {
                Ok(()) => self.prepare_recorder(),
                Err(reason) => window.set_message(words.invoke_ffmpeg_failed(reason.into())),
            }
        }
        let mut state = match (recorder.loading.borrow().is_some(), recorder.way.borrow().is_some()) {
            (true, _) => 5,
            (false, true) => 0,
            (false, false) if recorder.looking.borrow().is_some() => 1,
            (false, false) => 4,
        };
        let mut now = recorder.now.borrow_mut();
        if let Some(recording) = &mut *now {
            recording.watch();
            let progress = recording.progress();
            window.set_time(clock(progress.seconds).into());
            let mut size = format!("{:.1} MB", progress.bytes as f64 / 1e6);
            if progress.dropped > 0 {
                size = format!("{size}, {}", words.invoke_dropped(progress.dropped as i32));
            }
            window.set_size(size.into());
            state = if recording.is_stopping() { 3 } else { 2 };
            if !progress.silent.is_empty() {
                window.set_message(words.invoke_silent(progress.silent.join("; ").into()));
            }
            if let Some(ended) = progress.ended {
                let target = recording.target.clone();
                *now = None;
                state = 0;
                match ended {
                    Ok(()) => window.set_message(words.invoke_recorded(target.display().to_string().into())),
                    Err(reason) => window.set_message(words.invoke_not_recorded(reason.into())),
                }
                window.set_has_last(target.is_file());
                recorder.last.replace(Some(target));
            }
        }
        window.set_state(state);
    }

    fn hot_key_pressed(self: &Rc<App>) {
        if self.recorder.now.borrow().is_some() {
            return self.stop_recording();
        }
        if self.recorder.window.borrow().is_none() {
            self.show_recorder();
        }
        if self.recorder.way.borrow().is_some() {
            self.start_recording();
        }
    }

    /// The program ends: the file is finished first.
    pub fn end_recording(&self) {
        drop(self.recorder.now.take());
    }
}

fn name_of_way(way: Way) -> &'static str {
    match way {
        Way::Capture => "Windows.Graphics.Capture",
        Way::Gdi => "GDI",
    }
}

fn name_of_coder(coder: Coder) -> &'static str {
    match coder {
        Coder::NvencOnCard | Coder::Nvenc => "H.264 (NVIDIA)",
        Coder::AmfOnCard | Coder::Amf => "H.264 (AMD)",
        Coder::Qsv => "H.264 (Intel)",
        Coder::MediaFoundation => "H.264 (Media Foundation)",
        Coder::X264 => "H.264 (x264)",
    }
}
