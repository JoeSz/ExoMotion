//! What belongs to the video that is open: going on where it was left, its look, its tracks, bookmarks, single pictures.
use super::App;
use crate::improve::{Improve, IMPROVES};
use crate::look::{without_bars, Eyes, Fit, Look, EYES, FITS, RATIOS};
use crate::memory::{is_seen, key, place_to_go_on, Memo};
use crate::player::{clock, name, State, BARS};
use crate::settings::GoOn;
use crate::sound::Sound;
use crate::tracks::{Kind, Track};
use crate::{Entry, LookValues, MainWindow, Words};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// So often its place is written down while it is played.
const SAVE_EVERY: Duration = Duration::from_secs(5);
/// Music is only gone on with when it is as long as an audiobook.
const LONG_MUSIC: f64 = 1200.0;
/// So long the pictures are looked at for black bars.
const LOOK_FOR_BARS: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct Watching {
    file: String,
    /// `None`: not known yet, or it cannot be known.
    key: Option<String>,
    looking: Option<Receiver<Option<String>>>,
    memo: Memo,
    bookmarks: Vec<f64>,
    /// What mpv tells is still about the file before until it has opened more files than this one.
    loads: usize,
    /// So many tracks were there the last time: files beside the video are found a little later.
    tracks: usize,
    /// It follows another file, nobody asked for it: then nobody may be there to answer a question.
    by_itself: bool,
    /// What was remembered has been used.
    ready: bool,
    /// Since then the question is on the screen. Until it is answered, nothing new is remembered.
    asking: Option<Instant>,
    /// Where it was left the last time, while it is played from somewhere before that. It is only forgotten when it has got there.
    before: Option<f64>,
    saved: Option<Instant>,
    pub look: Look,
    pub sound: Sound,
    /// What mpv has been told.
    applied: BTreeMap<&'static str, String>,
    /// Since then black bars are looked for; and whether mpv has been asked for them.
    bars: Option<(Instant, bool)>,
    /// The user has chosen a track of this kind.
    chose_audio: bool,
    chose_subtitle: bool,
    chose_second: bool,
}

impl App {
    /// Another file begins.
    pub fn begin_watching(&self, file: &str, by_itself: bool) {
        self.end_watching();
        if self.watching.borrow().bars.is_some() {
            self.player.mpv().command(&["vf", "remove", "@exo-crop"]);
        }
        let (send, looking) = channel();
        let wanted = file.to_string();
        std::thread::spawn(move || send.send(key(&wanted)));
        let mut watching = self.watching.borrow_mut();
        *watching = Watching {
            file: file.into(),
            looking: Some(looking),
            look: self.settings.borrow().look.clone(),
            sound: self.settings.borrow().sound.clone(),
            applied: std::mem::take(&mut watching.applied),
            loads: self.player.state().loads,
            by_itself,
            ..Watching::default()
        };
        drop(watching);
        if let Some(window) = self.window.upgrade() {
            window.set_question("".into());
            self.show_bookmarks(&window);
            self.show_sound(&window);
        }
        self.show_look();
    }

    /// Before another file, "Stop" and the end of the program.
    pub fn end_watching(&self) {
        self.save_watching();
        let mut watching = self.watching.borrow_mut();
        watching.ready = false;
        watching.loads = self.player.state().loads;
        if watching.asking.take().is_some() {
            if let Some(window) = self.window.upgrade() {
                window.set_question("".into());
            }
        }
    }

    pub fn save_watching(&self) {
        let mut watching = self.watching.borrow_mut();
        let (Some(memory), Some(key)) = (&self.memory, watching.key.clone()) else { return };
        if !watching.ready || watching.asking.is_some() || self.private.get() {
            return;
        }
        let usual = self.settings.borrow().look.clone();
        watching.memo.look = (watching.look != usual).then(|| watching.look.clone());
        let usual = self.settings.borrow().sound.clone();
        watching.memo.sound = (watching.sound != usual).then(|| watching.sound.clone());
        memory.save(&key, &name(&watching.file), &watching.memo);
        watching.saved = Some(Instant::now());
    }

    /// Ten times a second.
    pub fn watch(&self, window: &MainWindow, state: &State) {
        if state.file.is_none() {
            return;
        }
        self.look_for_memo(window);
        let mut watching = self.watching.borrow_mut();
        let opened = state.loads > watching.loads && state.duration > 0.0 && !state.tracks.is_empty();
        let known = opened && state.tracks.len() == watching.tracks;
        watching.tracks = if opened { state.tracks.len() } else { 0 };
        if watching.key.is_some() && !watching.ready && known {
            watching.ready = true;
            drop(watching);
            self.use_memo(window, state);
            watching = self.watching.borrow_mut();
        }
        // Played on in another way, such as with the media key or the phone: from the beginning, and the way back is offered.
        if watching.asking.is_some_and(|since| since.elapsed() > Duration::from_secs(1)) && !state.paused {
            watching.asking = None;
            watching.before = Some(watching.memo.position);
            window.set_question("".into());
            window.invoke_offer_place();
        }
        if watching.ready && watching.asking.is_none() {
            let short_music = state.is_music() && state.duration < LONG_MUSIC;
            let wanted = self.settings.borrow().go_on != GoOn::Never && !short_music;
            let position = if state.ended { state.duration } else { state.position };
            watching.before = watching.before.filter(|before| wanted && position < *before);
            let place = watching.before.unwrap_or_else(|| place_to_go_on(position, state.duration));
            watching.memo.position = if wanted { place } else { 0.0 };
            watching.memo.duration = state.duration;
            watching.memo.seen |= is_seen(position, state.duration);
            let of = |kind| {
                let track = state.chosen(kind);
                track.map_or("no".into(), |track| track.file().map_or(track.id.to_string(), String::from))
            };
            if watching.chose_audio {
                watching.memo.audio = Some(of(Kind::Audio));
            }
            if watching.chose_subtitle {
                watching.memo.subtitle = Some(of(Kind::Subtitle));
            }
            if watching.chose_second {
                let second = state.tracks.iter().find(|track| track.is_second());
                let place = |track: &Track| track.file().map_or(track.id.to_string(), String::from);
                watching.memo.second_subtitle = second.map(place);
            }
            let due = watching.saved.is_none_or(|saved| saved.elapsed() > SAVE_EVERY);
            if due && !state.paused {
                drop(watching);
                self.save_watching();
            } else {
                drop(watching);
            }
        } else {
            drop(watching);
        }
        let before = self.watching.borrow().before;
        window.set_old_place(before.map(|before| clock(before).into()).unwrap_or_default());
        self.look_at_bars(window, state);
        self.show_look();
    }

    fn look_for_memo(&self, window: &MainWindow) {
        let mut watching = self.watching.borrow_mut();
        let Some(found) = watching.looking.as_ref().and_then(|looking| looking.try_recv().ok()) else {
            return;
        };
        watching.looking = None;
        watching.key = found;
        if let (Some(memory), Some(key)) = (&self.memory, watching.key.clone()) {
            watching.memo = memory.find(&key).unwrap_or_default();
            watching.bookmarks = memory.bookmarks(&key);
        }
        drop(watching);
        self.show_bookmarks(window);
    }

    /// The film looks and sounds as it did the last time, and it is asked whether it shall go on there.
    fn use_memo(&self, window: &MainWindow, state: &State) {
        let (memo, by_itself) = (self.watching.borrow().memo.clone(), self.watching.borrow().by_itself);
        if let Some(look) = memo.look {
            self.watching.borrow_mut().look = look;
        }
        if let Some(video) = memo.video.and_then(|wanted| find(state, Kind::Video, &wanted)) {
            self.player.set_track(Kind::Video, &video.id.to_string());
        }
        for (kind, wanted) in [(Kind::Audio, memo.audio), (Kind::Subtitle, memo.subtitle)] {
            let Some(wanted) = wanted else { continue };
            match find(state, kind, &wanted) {
                Some(track) => self.player.set_track(kind, &track.id.to_string()),
                None if wanted == "no" => self.player.set_track(kind, "no"),
                None if std::path::Path::new(&wanted).is_file() => self.player.add(kind, &wanted),
                None => {}
            }
        }
        if let Some(second) = memo.second_subtitle.and_then(|wanted| find(state, Kind::Subtitle, &wanted)) {
            self.player.set_second_subtitle(&second.id.to_string());
        }
        if let Some(sound) = memo.sound {
            self.watching.borrow_mut().sound = sound;
            self.show_sound(window);
        }
        if memo.position <= 0.0 {
            return;
        }
        match self.settings.borrow().go_on {
            GoOn::Never => {}
            _ if by_itself => {
                self.watching.borrow_mut().before = Some(memo.position);
                window.invoke_offer_place();
            }
            GoOn::ByItself => {
                self.watching.borrow_mut().before = Some(memo.position);
                self.player.go_to(memo.position);
            }
            GoOn::Ask => {
                self.player.pause();
                self.watching.borrow_mut().asking = Some(Instant::now());
                window.set_question(window.global::<Words>().invoke_go_on(clock(memo.position).into()));
                window.invoke_focus_keys();
            }
        }
    }

    pub fn answer(&self, go_on: bool) {
        let mut watching = self.watching.borrow_mut();
        if watching.asking.take().is_none() {
            return;
        }
        let position = watching.memo.position;
        // (Also when it goes on there: until it has got there.)
        watching.before = Some(position);
        drop(watching);
        if let Some(window) = self.window.upgrade() {
            window.set_question("".into());
            window.invoke_focus_keys();
            if !go_on {
                window.invoke_offer_place();
            }
        }
        self.player.go_to(if go_on { position } else { 0.0 });
        self.player.play();
    }

    /// Whether the question waits for its answer.
    pub fn is_asking(&self) -> bool {
        self.watching.borrow().asking.is_some()
    }

    /// Now it shall go on where it was left the last time.
    pub fn go_to_old_place(&self) {
        let before = self.watching.borrow().before;
        if let Some(before) = before {
            self.go_to(before);
            self.resume();
        }
    }

    /// Against combs: by itself, always, never.
    pub fn next_combs(&self, window: &MainWindow) {
        self.change_look(|look| look.set_combs((look.combs() + 1) % 3));
        let how = self.watching.borrow().look.combs() as i32;
        window.invoke_show_note(window.global::<Words>().invoke_combs(how));
    }

    /// "Improve the picture": off, natural, wow, a dark film.
    pub fn next_improve(&self, window: &MainWindow) {
        let next = (window.get_look().improve + 1) as usize % IMPROVES.len();
        self.pick_look(&format!("improve-{next}"));
        window.invoke_show_note(window.global::<Words>().invoke_improve_now(next as i32));
    }

    /// Another picture of a file that has several. (What was cut off belongs to the one before.)
    pub fn pick_video(&self, id: &str) {
        // (At once, and not what mpv says: it gives up the picture for a moment when the output for HDR begins.)
        self.watching.borrow_mut().memo.video = Some(id.into());
        self.change_look(|look| (look.crop, look.crop_to) = (String::new(), String::new()));
        self.player.set_track(Kind::Video, id);
    }

    /// The picture that was chosen, for mpv.
    pub fn video_track(&self) -> String {
        self.watching.borrow().memo.video.clone().unwrap_or("auto".into())
    }

    /// The user has chosen a track: it is remembered for this video.
    pub fn chose_track(&self, kind: Kind) {
        let mut watching = self.watching.borrow_mut();
        match kind {
            Kind::Video => {}
            Kind::Audio => watching.chose_audio = true,
            Kind::Subtitle => watching.chose_subtitle = true,
        }
    }

    pub fn pick_second(&self, id: &str) {
        self.watching.borrow_mut().chose_second = true;
        self.player.set_second_subtitle(id);
    }

    // Bookmarks

    fn show_bookmarks(&self, window: &MainWindow) {
        let watching = self.watching.borrow();
        let entry =
            |time: &f64| Entry { name: clock(*time).into(), id: time.to_string().into(), chosen: false };
        let entries: Vec<Entry> = watching.bookmarks.iter().map(entry).collect();
        window.set_bookmarks(ModelRc::new(VecModel::from(entries)));
    }

    pub fn toggle_bookmark(&self, window: &MainWindow) {
        let position = self.player.state().position;
        let mut watching = self.watching.borrow_mut();
        let (Some(memory), Some(key)) = (&self.memory, watching.key.clone()) else { return };
        let there = memory.toggle_bookmark(&key, position);
        watching.bookmarks = memory.bookmarks(&key);
        drop(watching);
        self.show_bookmarks(window);
        window.invoke_show_note(window.global::<Words>().invoke_bookmark(clock(position).into(), there));
    }

    /// This video, or (`everything`) all of them, with their bookmarks.
    pub fn forget(&self, everything: bool) {
        let mut watching = self.watching.borrow_mut();
        let Some(memory) = &self.memory else { return };
        match (everything, &watching.key) {
            (true, _) => memory.forget(None),
            (false, Some(key)) => memory.forget(Some(key)),
            (false, None) => return,
        }
        watching.memo = Memo::default();
        watching.before = None;
        watching.bookmarks.clear();
        (watching.chose_audio, watching.chose_subtitle, watching.chose_second) = (false, false, false);
        // (From now on it is remembered anew, but not at once.)
        watching.saved = Some(Instant::now());
        drop(watching);
        if let Some(window) = self.window.upgrade() {
            self.show_bookmarks(&window);
            window.invoke_tell(window.global::<Words>().invoke_forgotten(), 0, "".into());
        }
    }

    // The look

    /// Tells mpv and the window what is different.
    pub fn show_look(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.player.state();
        let number = |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0);
        let (width, height) = (number("dwidth"), number("dheight"));
        let video = if height > 0.0 { width / height } else { 0.0 };
        let room = f64::from(window.get_picture_width()) / f64::from(window.get_picture_height().max(1.0));
        let mut watching = self.watching.borrow_mut();
        // (An HDR film has its own light, and says in another way how light something is.)
        let mut look = watching.look.clone();
        let is_hdr = crate::hdr::is_hdr(state.detail("video-params/gamma"));
        window.set_film_hdr(is_hdr);
        if is_hdr {
            look.improve = Improve::Off;
        }
        for (name, mut value) in look.options(room, video) {
            if name == "hwdec" {
                value = crate::decoder::option(&self.settings.borrow().decoder, value != "auto");
            }
            // While bars are looked for, the pictures have to come through the memory.
            if watching.bars.is_some() && (name == "hwdec" || name == "vf") {
                continue;
            }
            if watching.applied.get(name) != Some(&value) {
                self.player.mpv().set(name, &value);
                watching.applied.insert(name, value);
            }
        }
        let values = values(&watching.look);
        drop(watching);
        if window.get_look() != values {
            window.set_look(values);
        }
    }

    /// Changes the look of this video.
    pub fn change_look(&self, change: impl FnOnce(&mut Look)) {
        change(&mut self.watching.borrow_mut().look);
        self.show_look();
    }

    /// The panel with the sliders.
    pub fn take_look(&self, values: &LookValues) {
        self.change_look(|look| {
            (look.brightness, look.contrast, look.saturation) =
                (values.brightness, values.contrast, values.saturation);
            (look.gamma, look.hue, look.sharpness) = (values.gamma, values.hue, values.sharpness);
            look.noise = values.noise.clamp(0, 100);
            look.improve = IMPROVES.get(values.improve as usize).copied().unwrap_or_default();
            look.improve_strength = values.improve_strength.clamp(0, 100);
            (look.smooth_bands, look.deinterlace) = (values.smooth_bands, values.deinterlace);
        });
    }

    pub fn usual_look(&self) {
        let usual = self.settings.borrow().look.clone();
        self.change_look(|look| *look = usual);
    }

    /// From now on every video without a look of its own is shown like this one.
    pub fn make_look_usual(&self) {
        let look = self.watching.borrow().look.for_all();
        self.settings.borrow_mut().look = look;
        self.settings.borrow().save();
    }

    pub fn next_fit(&self, window: &MainWindow) {
        self.change_look(|look| {
            let now = FITS.iter().position(|fit| *fit == look.fit).unwrap_or(0);
            look.fit = FITS[(now + 1) % FITS.len()];
        });
        window.invoke_show_note(window.global::<Words>().invoke_fit(window.get_look().fit));
    }

    /// `id`: "fit-2", "eyes-1": from the menu.
    pub fn pick_look(&self, id: &str) {
        let Some((what, number)) = id.rsplit_once('-') else { return };
        let number: usize = number.parse().unwrap_or(0);
        let state = self.player.state();
        let size = |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0);
        let (whole, shown) = ((size("width"), size("height")), size("dwidth") / size("dheight"));
        let ratio = RATIOS.get(number).copied().unwrap_or_default();
        self.change_look(|look| match what {
            "aspect" => {
                look.aspect = ratio.into();
                if !look.crop_to.is_empty() {
                    let to = look.crop_to.clone();
                    look.cut_to(&to, whole, shown);
                }
            }
            "crop" => look.cut_to(ratio, whole, shown),
            "fit" => look.fit = FITS.get(number).copied().unwrap_or(Fit::Whole),
            "eyes" => look.eyes = EYES.get(number).copied().unwrap_or(Eyes::Off),
            "combs" => look.set_combs(number),
            "improve" => look.improve = IMPROVES.get(number).copied().unwrap_or_default(),
            _ => {}
        });
    }

    /// The next one of `RATIOS`: `cut`: something is cut off, otherwise the picture is stretched.
    pub fn next_ratio(&self, window: &MainWindow, cut: bool) {
        let look = window.get_look();
        let next = (if cut { look.crop_to } else { look.aspect } + 1) as usize % RATIOS.len();
        self.pick_look(&format!("{}-{next}", if cut { "crop" } else { "aspect" }));
        window.invoke_show_note(window.global::<Words>().invoke_ratio_now(cut, next as i32));
    }

    pub fn zoom(&self, window: &MainWindow, larger: Option<bool>) {
        self.change_look(|look| match larger {
            Some(larger) => look.change_zoom(larger),
            None => (look.zoom, look.pan) = (1.0, (0.0, 0.0)),
        });
        let percent = (self.watching.borrow().look.zoom * 100.0).round();
        window.invoke_show_note(window.global::<Words>().invoke_zoom(percent as i32));
    }

    /// Dragged with the mouse, in shares of the window.
    pub fn pan(&self, x: f64, y: f64) {
        self.change_look(|look| {
            let far = |at: f64| at.clamp(-1.0, 1.0);
            look.pan = (far(look.pan.0 + x / look.zoom), far(look.pan.1 + y / look.zoom));
        });
    }

    /// Cuts black bars off, or shows them again. Only when the user asks for it.
    pub fn toggle_bars(&self, window: &MainWindow, state: &State) {
        let words = window.global::<Words>();
        if !self.watching.borrow().look.crop.is_empty() {
            self.change_look(|look| (look.crop, look.crop_to) = (String::new(), String::new()));
            window.invoke_show_note(words.invoke_bars(0));
            return;
        }
        if state.file.is_none() || state.paused || state.ended {
            window.invoke_show_note(words.invoke_bars(3));
            return;
        }
        let mut watching = self.watching.borrow_mut();
        watching.bars = Some((Instant::now(), false));
        let decoder = crate::decoder::option(&self.settings.borrow().decoder, true);
        watching.applied.insert("hwdec", decoder.clone());
        drop(watching);
        let mpv = self.player.mpv();
        mpv.set("hwdec", &decoder);
        mpv.command(&["vf", "add", "@exo-crop:lavfi=[cropdetect=limit=24/255:round=2:reset=0]"]);
        // (Nothing yet: so what was found in another video is forgotten.)
        mpv.ask(BARS);
        window.invoke_show_note(words.invoke_bars(1));
    }

    fn look_at_bars(&self, window: &MainWindow, state: &State) {
        let mut watching = self.watching.borrow_mut();
        let Some((began, asked)) = watching.bars else { return };
        if began.elapsed() < LOOK_FOR_BARS {
            return;
        }
        if !asked {
            watching.bars = Some((began, true));
            return self.player.mpv().ask(BARS);
        }
        let answer = state.detail(BARS);
        if !answer.contains("cropdetect") && began.elapsed() < LOOK_FOR_BARS * 2 {
            return self.player.mpv().ask(BARS);
        }
        watching.bars = None;
        let number = |name: &str| state.detail(name).parse::<f64>().unwrap_or(0.0);
        let found = without_bars(answer, number("width"), number("height"));
        self.player.mpv().command(&["vf", "remove", "@exo-crop"]);
        window.invoke_show_note(window.global::<Words>().invoke_bars(if found.is_some() { 2 } else { 4 }));
        (watching.look.crop, watching.look.crop_to) = (found.unwrap_or_default(), String::new());
    }

    // Parts and single pictures

    /// The first time the beginning of the part, then its end, then no part.
    pub fn step_loop(&self, window: &MainWindow, state: &State) {
        let set = |name: &str| !matches!(state.detail(name), "" | "no");
        let step = match (set("ab-loop-a"), set("ab-loop-b")) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        self.player.mpv().command(&["ab-loop"]);
        window.invoke_show_note(window.global::<Words>().invoke_part(step, clock(state.position).into()));
    }

    /// Saves the picture of now in the size of the video; `show`: and opens it in ExoImageViewer.
    pub fn save_picture(&self, window: &MainWindow, state: &State, show: bool) {
        let Some(file) = state.file.as_deref().filter(|_| !state.is_music()) else { return };
        // (Without a folder for pictures: beside the other things of the user.)
        let of = |dirs: directories::UserDirs| dirs.picture_dir().unwrap_or(dirs.home_dir()).to_path_buf();
        let folder = directories::UserDirs::new().map(of);
        let folder = folder.unwrap_or_else(std::env::temp_dir).join("ExoMotion");
        if let Err(err) = std::fs::create_dir_all(&folder) {
            window.invoke_tell(format!("{}: {err}", folder.display()).into(), 2, "".into());
            return;
        }
        let film = name(file);
        let film = film.rsplit_once('.').map_or(film.as_str(), |(name, _)| name);
        // (Of an address its signs that no file name may have.)
        let film: String =
            film.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c }).take(120).collect();
        let time = clock(state.position).replace(':', ".");
        let names = (1..).map(|number| match number {
            1 => format!("{film} {time}.png"),
            _ => format!("{film} {time} ({number}).png"),
        });
        let Some(target) = names.map(|name| folder.join(name)).find(|place| !place.exists()) else { return };
        self.player.mpv().command(&["screenshot-to-file", &target.to_string_lossy(), "video"]);
        window.invoke_tell(
            window.global::<Words>().invoke_saved(target.display().to_string().into()),
            1,
            "".into(),
        );
        if show {
            std::thread::spawn(move || {
                // mpv writes it now: ready is what does not grow any more.
                let (mut size, end) = (0, Instant::now() + Duration::from_secs(10));
                while Instant::now() < end {
                    std::thread::sleep(Duration::from_millis(150));
                    let now = std::fs::metadata(&target).map_or(0, |meta| meta.len());
                    if now > 0 && now == size {
                        return crate::integrate::show_picture(&target);
                    }
                    size = now;
                }
            });
        }
    }
}

/// The track that was remembered: by its file, or by its number inside the video.
fn find<'a>(state: &'a State, kind: Kind, wanted: &str) -> Option<&'a Track> {
    let is_it =
        |track: &&Track| track.is(kind) && (track.id.to_string() == wanted || track.file() == Some(wanted));
    state.tracks.iter().find(is_it)
}

fn values(look: &Look) -> LookValues {
    LookValues {
        fit: FITS.iter().position(|fit| *fit == look.fit).unwrap_or(0) as i32,
        eyes: EYES.iter().position(|eyes| *eyes == look.eyes).unwrap_or(0) as i32,
        swap_eyes: look.swap_eyes,
        mirror: look.mirror,
        flip: look.flip,
        without_bars: !look.crop.is_empty() && look.crop_to.is_empty(),
        aspect: RATIOS.iter().position(|ratio| *ratio == look.aspect).unwrap_or(0) as i32,
        crop_to: RATIOS.iter().position(|ratio| *ratio == look.crop_to).unwrap_or(0) as i32,
        zoomed: look.zoom > 1.0,
        brightness: look.brightness,
        contrast: look.contrast,
        saturation: look.saturation,
        gamma: look.gamma,
        hue: look.hue,
        sharpness: look.sharpness,
        noise: look.noise,
        improve: IMPROVES.iter().position(|how| *how == look.improve).unwrap_or(0) as i32,
        improve_strength: look.improve_strength,
        smooth_bands: look.smooth_bands,
        deinterlace: look.deinterlace,
        combs: look.combs() as i32,
    }
}
