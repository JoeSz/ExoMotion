//! Cutting and converting: the bar below the video and the window. The work is done by the plugin (plugins/cutter), a program of its own.
use super::{list, App};
use crate::player::clock;
use crate::plugins::{Worker, CUTTER};
use crate::talk_cutter::{
    About, Answer, Audio, Convert, Cut, End, Form, Hdr, Job, Note, Order, Span, Speed, Tools, Video, Wishes,
};
use crate::{AppIcons, ConvertRow, ConvertValues, ConvertWindow, CutPart, MainWindow, Words};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// In the order of the window.
const VIDEOS: [Video; 5] = [Video::X265, Video::X264, Video::Av1, Video::Card, Video::Copy];
const SPEEDS: [Speed; 3] = [Speed::Medium, Speed::Slow, Speed::Slower];
const HDRS: [Hdr; 3] = [Hdr::Keep, Hdr::Sdr, Hdr::Skip];
const AUDIOS: [Audio; 3] = [Audio::Smart, Audio::Copy, Audio::Convert];
const FORMS: [Form; 7] = [Form::Mkv, Form::Mp4, Form::Webm, Form::Keep, Form::Mp3, Form::M4a, Form::Flac];
const HEIGHTS: [i32; 4] = [0, 1080, 720, 480];
/// So many seconds are tried.
const TRIAL: u32 = 10;

fn place<T: PartialEq>(all: &[T], one: &T) -> i32 {
    all.iter().position(|other| other == one).unwrap_or(0) as i32
}

fn at<T: Copy + Default>(all: &[T], place: i32) -> T {
    all.get(place.max(0) as usize).copied().unwrap_or_default()
}

fn shown(wishes: &Wishes) -> ConvertValues {
    ConvertValues {
        video: place(&VIDEOS, &wishes.video),
        crf: wishes.crf,
        crf_av1: wishes.crf_av1,
        speed: place(&SPEEDS, &wishes.speed),
        ten_bit: wishes.ten_bit,
        detail: wishes.detail,
        extra: wishes.extra.as_str().into(),
        height: place(&HEIGHTS, &wishes.height),
        bars: wishes.bars,
        hdr: place(&HDRS, &wishes.hdr),
        audio: place(&AUDIOS, &wishes.audio),
        form: place(&FORMS, &wishes.form),
    }
}

fn wanted(values: &ConvertValues) -> Wishes {
    Wishes {
        video: at(&VIDEOS, values.video),
        crf: values.crf,
        crf_av1: values.crf_av1,
        speed: at(&SPEEDS, values.speed),
        ten_bit: values.ten_bit,
        detail: values.detail,
        extra: values.extra.trim().into(),
        height: at(&HEIGHTS, values.height),
        bars: values.bars,
        hdr: at(&HDRS, values.hdr),
        audio: at(&AUDIOS, values.audio),
        form: at(&FORMS, values.form),
    }
}

/// What the plugin is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Doing {
    #[default]
    Nothing,
    Looking,
    Cutting,
    Converting,
    Trying,
}

/// A file in the window that converts.
#[derive(Clone)]
struct Listed {
    path: String,
    about: About,
    parts: Vec<Span>,
}

#[derive(Default)]
pub struct Cutter {
    worker: RefCell<Option<Worker<Answer>>>,
    doing: Cell<Doing>,
    paused: Cell<bool>,
    // Cutting: the parts of the video that is open.
    file: RefCell<String>,
    parts: RefCell<Vec<Span>>,
    /// A part has begun here and has no end yet.
    begun: Cell<Option<f64>>,
    /// Where each part would begin without packing again.
    begins: RefCell<Vec<f64>>,
    // Converting
    pub window: RefCell<Option<ConvertWindow>>,
    files: RefCell<Vec<Listed>>,
    rows: Rc<VecModel<ConvertRow>>,
    /// Which rows the plugin is working on, in its order.
    jobs: RefCell<Vec<usize>>,
    /// Done, left out, failed; and the bytes before and after.
    count: Cell<([usize; 3], u64, u64)>,
    last: RefCell<Option<String>>,
    #[cfg(windows)]
    loading: RefCell<Option<std::sync::mpsc::Receiver<Result<(), String>>>>,
    /// Since then the user knows that closing ends the work.
    warned: Cell<Option<Instant>>,
}

/// ffmpeg or ffprobe: loaded by the button, or that of the system.
pub fn tool(name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let loaded = crate::load_mpv::ffmpeg_folder().map(|folder| folder.join(format!("{name}.exe")));
        if let Some(place) = loaded.filter(|place| place.is_file()) {
            return Some(place);
        }
    }
    crate::web::find(name)
}

fn tools() -> Option<Tools> {
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    Some(Tools { ffmpeg: text(tool("ffmpeg")?), ffprobe: text(tool("ffprobe")?) })
}

/// For new files when nothing can be written beside the old one.
fn videos_folder() -> String {
    let dirs = directories::UserDirs::new();
    let videos = dirs.map(|dirs| dirs.video_dir().unwrap_or(dirs.home_dir()).to_path_buf());
    videos.unwrap_or_else(std::env::temp_dir).join("ExoMotion").to_string_lossy().into_owned()
}

/// "1:02:03.4"
fn exact_clock(seconds: f64) -> String {
    let tenths = (seconds * 10.0).round() / 10.0;
    format!("{}.{}", clock(tenths.floor()), ((tenths - tenths.floor()) * 10.0).round() as i32)
}

fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.2} GB", bytes as f64 / 1e9)
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

fn name_of(path: &str) -> String {
    Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The parts with an end, and the one that has only begun: it goes up to the end of the video.
fn whole_parts(parts: &[Span], begun: Option<f64>, duration: f64) -> Vec<Span> {
    let open = begun.filter(|from| *from < duration - 0.05).map(|from| Span { from, to: duration });
    parts.iter().copied().chain(open).collect()
}

impl App {
    fn tell_cutter(&self, order: &Order) -> Result<(), String> {
        let mut worker = self.cutter.worker.borrow_mut();
        if worker.is_none() {
            let plugin = self.plugin(CUTTER).ok_or("plugins/cutter")?;
            let mut new = Worker::start(&plugin.path()?)?;
            new.say(&Order::Tools(tools().ok_or("ffmpeg")?));
            *worker = Some(new);
        }
        let good = worker.as_mut().is_some_and(|worker| worker.say(order));
        good.then_some(()).ok_or_else(|| "the plugin has ended".into())
    }

    /// Begins something, unless something is being done already.
    fn let_cutter(&self, doing: Doing, order: &Order) -> bool {
        if self.cutter.doing.get() != Doing::Nothing {
            return false;
        }
        match self.tell_cutter(order) {
            Ok(()) => {
                self.cutter.doing.set(doing);
                self.cutter.paused.set(false);
            }
            Err(reason) => {
                if let Some(window) = self.window.upgrade() {
                    window.invoke_tell(window.global::<Words>().invoke_not_cut(reason.into()), 2, "".into());
                }
            }
        }
        self.cutter.doing.get() == doing
    }

    fn show_missing(&self) {
        let missing = match tools() {
            Some(_) => 0,
            None if cfg!(windows) => 2,
            None => 1,
        };
        if let Some(window) = self.window.upgrade() {
            window.set_ffmpeg_missing(missing);
        }
        if let Some(window) = &*self.cutter.window.borrow() {
            window.set_missing(missing);
        }
    }

    // Cutting

    pub fn toggle_cutting(&self, window: &MainWindow) {
        let on = !window.get_cutting() && window.get_loaded() && self.plugin(CUTTER).is_some();
        window.set_cutting(on);
        if on {
            let cutting = self.settings.borrow().cutting.clone();
            window.set_cut_exact(cutting.exact);
            window.set_cut_together(cutting.together);
            self.show_missing();
            self.show_parts(window);
        }
    }

    pub fn take_cut_wishes(&self, window: &MainWindow) {
        let mut settings = self.settings.borrow_mut();
        settings.cutting.exact = window.get_cut_exact();
        settings.cutting.together = window.get_cut_together();
    }

    /// A part begins or ends at the picture that is seen.
    pub fn mark_cut(&self, window: &MainWindow, begin: bool) {
        let state = self.player.state();
        if self.plugin(CUTTER).is_none() || state.file.is_none() || state.duration <= 0.0 {
            return;
        }
        if !window.get_cutting() {
            self.toggle_cutting(window);
        }
        let now = state.position;
        if begin {
            self.cutter.begun.set(Some(now));
        } else {
            // Without a beginning it is the first part of the video.
            let from = self.cutter.begun.take().unwrap_or(0.0);
            if from < now - 0.05 {
                let mut parts = self.cutter.parts.borrow_mut();
                parts.push(Span { from, to: now });
                parts.sort_by(|a, b| a.from.total_cmp(&b.from));
            } else {
                self.cutter.begun.set(Some(from));
                window.invoke_tell(window.global::<Words>().invoke_ends_before(), 3, "".into());
            }
        }
        self.show_parts(window);
    }

    fn cut_parts(&self) -> Vec<Span> {
        whole_parts(&self.cutter.parts.borrow(), self.cutter.begun.get(), self.player.state().duration)
    }

    /// Fills the bar, and asks where the parts would begin.
    fn show_parts(&self, window: &MainWindow) {
        self.cutter.begins.borrow_mut().clear();
        self.fill_parts(window);
        let parts = self.cut_parts();
        let path = self.cutter.file.borrow().clone();
        if !parts.is_empty() && tools().is_some() {
            let _ = self.tell_cutter(&Order::Keys { path, parts });
        }
    }

    fn fill_parts(&self, window: &MainWindow) {
        let (parts, open) = (self.cut_parts(), self.cutter.begun.get().is_some());
        let begins = self.cutter.begins.borrow();
        let last = parts.len().saturating_sub(1);
        let words = window.global::<Words>();
        let one = |(number, part): (usize, &Span)| {
            let to = if open && number == last {
                words.invoke_to_the_end().to_string()
            } else {
                exact_clock(part.to)
            };
            CutPart {
                from: part.from as f32,
                to: part.to as f32,
                name: format!("{} – {to}", exact_clock(part.from)).into(),
            }
        };
        let all: Vec<CutPart> = parts.iter().enumerate().map(one).collect();
        let earlier = parts
            .iter()
            .zip(begins.iter())
            .enumerate()
            .filter(|(_, (part, begins))| part.from - **begins > 0.05);
        let earlier: Vec<String> = earlier
            .map(|(number, (_, begins))| format!("{}: {}", number + 1, exact_clock(*begins)))
            .collect();
        window.set_cut_begins(earlier.join(", ").into());
        window.set_cut_parts(ModelRc::new(VecModel::from(all)));
    }

    pub fn remove_part(&self, window: &MainWindow, number: i32) {
        let mut parts = self.cutter.parts.borrow_mut();
        if (number as usize) < parts.len() {
            parts.remove(number as usize);
        } else {
            self.cutter.begun.set(None);
        }
        drop(parts);
        self.show_parts(window);
    }

    pub fn play_part(&self, number: i32) {
        if let Some(part) = self.cut_parts().get(number as usize) {
            self.player.go_to(part.from);
        }
    }

    pub fn save_cut(&self, window: &MainWindow) {
        let settings = self.settings.borrow().cutting.clone();
        let parts = self.cut_parts();
        let order = Order::Cut(Cut {
            path: self.cutter.file.borrow().clone(),
            together: settings.together && parts.len() > 1,
            parts,
            exact: settings.exact,
            word: window.global::<Words>().invoke_cut_word().into(),
            otherwise: videos_folder(),
        });
        if self.let_cutter(Doing::Cutting, &order) {
            window.set_plugin_running(window.global::<Words>().invoke_is_cut());
        }
    }

    // Converting

    /// The video that is open, or its parts, are in the list from the start.
    pub fn show_converter(self: &Rc<App>) {
        if self.plugin(CUTTER).is_none() {
            return;
        }
        if self.cutter.window.borrow().is_none() {
            let window = match ConvertWindow::new() {
                Ok(window) => window,
                Err(err) => return eprintln!("exomotion: converter: {err}"),
            };
            self.connect_converter(&window);
            let settings = self.settings.borrow();
            super::skins::dress_all_parts(&window);
            window.set_app_icon(window.global::<AppIcons>().invoke_at(settings.icon_number() as i32));
            window.set_wishes(shown(&settings.convert));
            window.set_below(settings.cutting.below);
            window.set_files(self.cutter.rows.clone().into());
            drop(settings);
            self.cutter.window.replace(Some(window));
        }
        self.show_missing();
        if let Some(window) = &*self.cutter.window.borrow() {
            let _ = window.show();
        }
        let file = self.player.state().file.filter(|file| Path::new(file).is_file());
        if let (Some(file), Doing::Nothing) = (file, self.cutter.doing.get()) {
            let parts = if *self.cutter.file.borrow() == file { self.cut_parts() } else { Vec::new() };
            let there = self.cutter.files.borrow().iter().position(|listed| listed.path == file);
            match there {
                Some(place) => {
                    self.cutter.files.borrow_mut()[place].parts = parts;
                    self.fill_row(place);
                }
                None => self.look_at(vec![file]),
            }
        }
    }

    fn look_at(&self, paths: Vec<String>) {
        let below = self.cutter.window.borrow().as_ref().is_some_and(ConvertWindow::get_below);
        if !paths.is_empty() && tools().is_some() {
            self.let_cutter(Doing::Looking, &Order::Look { paths, below });
        }
    }

    /// Everything about a file that does not change while it is converted.
    fn fill_row(&self, place: usize) {
        let (files, Some(main)) = (self.cutter.files.borrow(), self.window.upgrade()) else { return };
        let Some(file) = files.get(place) else { return };
        let words = main.global::<Words>();
        let about = &file.about;
        let mut facts = Vec::new();
        if about.height > 0 {
            facts.push(format!("{} × {}", about.width, about.height));
        }
        facts.extend([about.video.clone(), about.hdr.clone()].into_iter().filter(|fact| !fact.is_empty()));
        facts.extend([clock(about.seconds), size(about.bytes)]);
        if !file.parts.is_empty() {
            facts.push(words.invoke_so_many_parts(file.parts.len() as i32).into());
        }
        if about.spatial {
            facts.push(words.invoke_spatial().into());
        }
        let row = ConvertRow {
            name: name_of(&file.path).into(),
            about: facts.join(", ").into(),
            chosen: true,
            ..ConvertRow::default()
        };
        if place < self.cutter.rows.row_count() {
            self.cutter.rows.set_row_data(place, row);
        } else {
            self.cutter.rows.push(row);
        }
    }

    fn change_row(&self, place: usize, change: impl FnOnce(&mut ConvertRow)) {
        if let Some(mut row) = self.cutter.rows.row_data(place) {
            change(&mut row);
            self.cutter.rows.set_row_data(place, row);
        }
    }

    fn start_converting(&self, trial: bool) {
        let borrowed = self.cutter.window.borrow();
        let Some(window) = &*borrowed else { return };
        let wishes = wanted(&window.get_wishes());
        {
            let mut settings = self.settings.borrow_mut();
            settings.convert = wishes.clone();
            settings.cutting.below = window.get_below();
            settings.save();
        }
        let chosen = |place: &usize| self.cutter.rows.row_data(*place).is_some_and(|row| row.chosen);
        let mut places: Vec<usize> = (0..self.cutter.rows.row_count()).filter(chosen).collect();
        if trial {
            places.truncate(1);
        }
        if places.is_empty() {
            return;
        }
        let files = self.cutter.files.borrow();
        let job =
            |place: &usize| Job { path: files[*place].path.clone(), parts: files[*place].parts.clone() };
        let jobs = places.iter().map(job).collect();
        let trial_seconds = if trial { TRIAL } else { 0 };
        let order =
            Order::Convert(Convert { jobs, wishes, trial: trial_seconds, otherwise: videos_folder() });
        let doing = if trial { Doing::Trying } else { Doing::Converting };
        if self.let_cutter(doing, &order) {
            for place in &places {
                self.change_row(*place, |row| (row.state, row.part, row.note) = (0, 0.0, "".into()));
            }
            self.cutter.jobs.replace(places);
            self.cutter.count.set(Default::default());
            window.set_message("".into());
            window.set_all(0.0);
        }
    }

    fn connect_converter(self: &Rc<App>, window: &ConvertWindow) {
        let app = self.clone();
        window.on_add_files(move || {
            let (dialog, app) = (app.dialog(), app.clone());
            super::later(async move {
                let files = dialog.pick_files().await.unwrap_or_default();
                app.look_at(list::texts(files.iter().map(|file| file.path().to_path_buf())));
            });
        });
        let app = self.clone();
        window.on_add_folder(move || {
            let (dialog, app) = (app.dialog(), app.clone());
            super::later(async move {
                if let Some(folder) = dialog.pick_folder().await {
                    app.look_at(list::texts([folder.path().to_path_buf()]));
                }
            });
        });
        let app = self.clone();
        window.on_dropped(move |data| {
            let files = data.file_paths().map(|paths| list::texts(paths.map(|path| path.to_path_buf())));
            app.look_at(files.unwrap_or_default());
        });
        let app = self.clone();
        window.on_clear(move || {
            app.cutter.files.borrow_mut().clear();
            app.cutter.rows.set_vec(Vec::new());
        });
        let app = self.clone();
        window.on_choose(move |place, on| app.change_row(place as usize, |row| row.chosen = on));
        let app = self.clone();
        window.on_start(move || app.start_converting(false));
        let app = self.clone();
        window.on_try_it(move || app.start_converting(true));
        let app = self.clone();
        window.on_pause(move || {
            let _ = app.tell_cutter(if app.cutter.paused.get() { &Order::GoOn } else { &Order::Pause });
        });
        let app = self.clone();
        window.on_skip(move || drop(app.tell_cutter(&Order::Skip)));
        let app = self.clone();
        window.on_stop(move || app.stop_cutter());
        let app = self.clone();
        window.on_play_last(move || {
            let last = app.cutter.last.borrow().clone();
            app.open(last.into_iter().collect());
        });
        let app = self.clone();
        window.on_load_ffmpeg(move || app.load_ffmpeg_for_cutter());
        let weak = window.as_weak();
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });
    }

    pub fn stop_cutter(&self) {
        if self.cutter.doing.get() != Doing::Nothing {
            let _ = self.tell_cutter(&Order::Cancel);
        }
    }

    /// `false`: a file is being made, and the user has just been told that closing would end that.
    pub fn may_close(&self) -> bool {
        let works = matches!(self.cutter.doing.get(), Doing::Cutting | Doing::Converting);
        let knows = self.cutter.warned.get().is_some_and(|since| since.elapsed() < Duration::from_secs(8));
        if !works || knows {
            return true;
        }
        self.cutter.warned.set(Some(Instant::now()));
        // (It has to be seen.)
        if self.away.get() {
            self.come_forward();
        }
        if let Some(window) = self.window.upgrade() {
            window.invoke_tell(window.global::<Words>().invoke_still_works(), 3, "".into());
        }
        false
    }

    #[cfg(not(windows))]
    pub fn load_ffmpeg_for_cutter(self: &Rc<App>) {
        let app = self.clone();
        super::setup::offer(&[crate::setup::Thing::Ffmpeg], super::setup::Reason::Cutting, true, move || {
            app.show_missing();
        });
    }

    #[cfg(windows)]
    pub fn load_ffmpeg_for_cutter(&self) {
        if self.cutter.loading.borrow().is_some() {
            return;
        }
        let (send, loading) = std::sync::mpsc::channel();
        let weak = self.window.clone();
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(-1);
            let report = |share: f32| {
                let percent = (share * 100.0) as i32;
                if last.replace(percent) != percent {
                    let _ = weak.upgrade_in_event_loop(move |window| window.set_plugin_part(share));
                }
            };
            send.send(crate::load_mpv::load_ffmpeg(&report, &std::sync::atomic::AtomicBool::new(false)))
        });
        if let Some(window) = self.window.upgrade() {
            window.set_plugin_running("ffmpeg".into());
        }
        self.cutter.loading.replace(Some(loading));
    }

    #[cfg(windows)]
    fn watch_loading(&self, window: &MainWindow) {
        let loaded = self.cutter.loading.borrow().as_ref().and_then(|loading| loading.try_recv().ok());
        let Some(loaded) = loaded else { return };
        self.cutter.loading.replace(None);
        window.set_plugin_running("".into());
        window.set_plugin_part(0.0);
        match loaded {
            Ok(()) => self.show_parts(window),
            Err(reason) => {
                window.invoke_tell(
                    window.global::<Words>().invoke_ffmpeg_failed(reason.into()),
                    2,
                    "".into(),
                );
            }
        }
        self.show_missing();
    }

    /// Ten times a second.
    pub fn watch_cutter(&self) {
        let Some(window) = self.window.upgrade() else { return };
        #[cfg(windows)]
        self.watch_loading(&window);
        // Another video: its parts begin anew.
        let file = self.player.state().file.unwrap_or_default();
        if *self.cutter.file.borrow() != file {
            self.cutter.file.replace(file.clone());
            self.cutter.parts.borrow_mut().clear();
            self.cutter.begun.set(None);
            self.cutter.begins.borrow_mut().clear();
            self.fill_parts(&window);
            if file.is_empty() || !Path::new(&file).is_file() {
                window.set_cutting(false);
            }
        }
        loop {
            let heard = match &*self.cutter.worker.borrow() {
                Some(worker) => worker.hear(),
                None => return,
            };
            match heard {
                Ok(Some(answer)) => self.hear_cutter(&window, answer),
                Ok(None) => break,
                Err(()) => {
                    self.cutter.worker.replace(None);
                    if self.cutter.doing.get() != Doing::Nothing {
                        window.invoke_tell(
                            window.global::<Words>().invoke_not_cut("the plugin has ended".into()),
                            2,
                            "".into(),
                        );
                        self.end_of_work(&window);
                    }
                    break;
                }
            }
        }
        if let Some(converter) = &*self.cutter.window.borrow() {
            converter.set_state(match (self.cutter.doing.get(), self.cutter.paused.get()) {
                (Doing::Nothing, _) => 0,
                (Doing::Looking | Doing::Cutting, _) => 1,
                (_, false) => 2,
                (_, true) => 3,
            });
        }
    }

    fn end_of_work(&self, window: &MainWindow) {
        self.cutter.doing.set(Doing::Nothing);
        self.cutter.paused.set(false);
        window.set_plugin_running("".into());
        window.set_plugin_part(0.0);
        if let Some(converter) = &*self.cutter.window.borrow() {
            converter.set_now("".into());
        }
    }

    fn hear_cutter(&self, window: &MainWindow, answer: Answer) {
        let words = window.global::<Words>();
        let doing = self.cutter.doing.get();
        let borrowed = self.cutter.window.borrow();
        let converter = borrowed.as_ref();
        match answer {
            Answer::Keys { path, begins } => {
                if path == *self.cutter.file.borrow() {
                    self.cutter.begins.replace(begins);
                    self.fill_parts(window);
                }
            }
            Answer::Looked { path, about } => {
                let mut files = self.cutter.files.borrow_mut();
                if files.iter().any(|file| file.path == path) {
                    return;
                }
                let parts = if path == *self.cutter.file.borrow() { self.cut_parts() } else { Vec::new() };
                files.push(Listed { path, about, parts });
                let place = files.len() - 1;
                drop(files);
                self.fill_row(place);
            }
            Answer::LookedAll => {}
            Answer::Progress { number, value, all, speed, left, bytes } => {
                window.set_plugin_part(all as f32);
                let Some(converter) = converter.filter(|_| doing != Doing::Cutting) else { return };
                let jobs = self.cutter.jobs.borrow();
                let Some(place) = jobs.get(number) else { return };
                self.change_row(*place, |row| (row.state, row.part) = (1, value as f32));
                converter.set_all(all as f32);
                let name = name_of(&self.cutter.files.borrow()[*place].path);
                window.set_plugin_running(words.invoke_converts(number as i32 + 1, jobs.len() as i32));
                let left = if left < 0.0 { "–".to_string() } else { clock(left) };
                let bytes = if bytes == 0 { "–".to_string() } else { size(bytes) };
                converter.set_now(words.invoke_converts_now(
                    format!("{}/{}", number + 1, jobs.len()).into(),
                    name.into(),
                    left.into(),
                    format!("{speed:.1}×").into(),
                    bytes.into(),
                ));
            }
            Answer::Paused => self.cutter.paused.set(true),
            Answer::GoesOn => self.cutter.paused.set(false),
            Answer::File { number, end, path, reason, notes, before, after } => {
                let mut told: Vec<String> = notes.iter().map(|note| self.note(&words, *note)).collect();
                if end == End::Failed {
                    told.insert(0, reason);
                }
                if end == End::Done {
                    self.cutter.last.replace(Some(path.clone()));
                }
                let doing_cut = doing == Doing::Cutting;
                if doing_cut {
                    let told = told.join(" ");
                    window.invoke_tell(
                        match end {
                            End::Done => words.invoke_cut_saved(name_of(&path).into(), told.into()),
                            _ => words.invoke_not_cut(told.into()),
                        },
                        if end == End::Done { 1 } else { 2 },
                        "".into(),
                    );
                    return;
                }
                let (mut count, mut bytes_before, mut bytes_after) = self.cutter.count.get();
                count[end as usize] += 1;
                if end == End::Done {
                    (bytes_before, bytes_after) = (bytes_before + before, bytes_after + after);
                    if before > 0 {
                        let percent = (100.0 - after as f64 * 100.0 / before as f64).round();
                        told.insert(0, format!("{} → {} ({:+} %)", size(before), size(after), -percent));
                    }
                }
                self.cutter.count.set((count, bytes_before, bytes_after));
                let place = self.cutter.jobs.borrow().get(number).copied();
                if let Some(place) = place {
                    self.change_row(place, |row| {
                        row.state = if doing == Doing::Trying { 0 } else { 2 + end as i32 };
                        row.note = told.join(" ").into();
                        // (Not once more by mistake.)
                        row.chosen = doing == Doing::Trying || end == End::Failed;
                    });
                }
                if let (Some(converter), End::Done) = (converter, end) {
                    converter.set_has_last(true);
                }
            }
            Answer::Finished => {
                let ([done, left_out, failed], before, after) = self.cutter.count.get();
                if let (Some(converter), Doing::Converting) = (converter, doing) {
                    converter.set_all(1.0);
                    let saved = if after <= before {
                        size(before - after)
                    } else {
                        format!("-{}", size(after - before))
                    };
                    let text =
                        words.invoke_converted(done as i32, left_out as i32, failed as i32, saved.into());
                    if let Some(main) = self.window.upgrade() {
                        self.notify_ready(&main, &text);
                    }
                    converter.set_message(text);
                } else if let (Some(converter), Doing::Trying) = (converter, doing) {
                    if done > 0 {
                        converter.set_message(words.invoke_tried(size(after).into()));
                    }
                }
                let tried = (doing == Doing::Trying && done > 0).then(|| self.cutter.last.borrow().clone());
                drop(borrowed);
                self.end_of_work(window);
                if let Some(Some(last)) = tried {
                    self.open(vec![last]);
                }
            }
        }
    }

    fn note(&self, words: &Words, note: Note) -> String {
        words.invoke_cutter_note(note as i32).into()
    }

    /// The program ends. (A file that is not complete is deleted by the plugin.)
    pub fn end_cutter(&self) {
        drop(self.cutter.worker.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_chosen_comes_back() {
        let wishes = Wishes {
            video: Video::Card,
            speed: Speed::Slower,
            hdr: Hdr::Skip,
            audio: Audio::Copy,
            form: Form::Flac,
            height: 480,
            extra: "psy-rd=2".into(),
            ..Wishes::default()
        };
        assert_eq!(wanted(&shown(&wishes)), wishes);
        assert_eq!(wanted(&shown(&Wishes::default())), Wishes::default());
    }

    #[test]
    fn parts_and_times() {
        let parts = [Span { from: 1.0, to: 2.0 }];
        assert_eq!(whole_parts(&parts, Some(5.0), 9.0), [parts[0], Span { from: 5.0, to: 9.0 }]);
        assert_eq!(whole_parts(&parts, Some(9.0), 9.0), parts);
        assert_eq!((exact_clock(59.96).as_str(), exact_clock(62.34).as_str()), ("1:00.0", "1:02.3"));
        assert_eq!((size(1_500_000).as_str(), size(4_210_000_000).as_str()), ("1.5 MB", "4.21 GB"));
    }
}
