//! What is played and how: the state for the window, and the orders for mpv.
use crate::mpv::{Event, Mpv};
use crate::painter::{Painter, Scene, Size};
use crate::settings::{self, Settings};
use crate::sound::{Bands, Sound};
use crate::subtitles::SubtitleLook;
use crate::tracks::{first_subtitle, list, Chapter, Kind, Output, Track};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const LOUDEST: f64 = 200.0;
/// One step of the keys and of the wheel, in percent.
pub const LOUDER: f64 = 5.0;
/// One step of the keys for sound or subtitles that come too early or too late, in seconds.
pub const DELAY: f64 = 0.05;
/// What "File information" tells and what the look of the picture needs, by the names of mpv.
const DETAILS: [&str; 38] = [
    "metadata",
    "metadata/by-key/title",
    "metadata/by-key/artist",
    "metadata/by-key/album",
    "file-format",
    "file-size",
    "video-format",
    "width",
    "height",
    "container-fps",
    "video-bitrate",
    "video-params/pixelformat",
    "video-params/primaries",
    "video-params/gamma",
    "hwdec-current",
    "audio-codec-name",
    "audio-params/samplerate",
    "audio-params/channel-count",
    "audio-bitrate",
    "audio-out-params/format",
    "frame-drop-count",
    "dwidth",
    "dheight",
    "ab-loop-a",
    "ab-loop-b",
    "media-title",
    "paused-for-cache",
    "cache-buffering-state",
    // The window of mpv for HDR (src/app/hdr.rs).
    "current-vo",
    "video-target-params/gamma",
    "osd-width",
    "osd-height",
    // What is left free around the video in what mpv draws on, and what the subtitles say now (`SAYS`).
    "osd-dimensions/ml",
    "osd-dimensions/mr",
    "osd-dimensions/mt",
    "osd-dimensions/mb",
    SAYS[0],
    SAYS[1],
];
/// The subtitles and the second ones, with the marks of .ass.
const SAYS: [&str; 2] = ["sub-text/ass", "secondary-sub-text/ass"];
/// What was found about black bars. mpv only tells it when it is asked (`Mpv::ask`).
pub const BARS: &str = "vf-metadata/exo-crop";
/// What yt-dlp has told about a page. mpv does not always give the title in it to `media-title`.
const PAGE: &str = "user-data/mpv/ytdl/json-subprocess-result/stdout";
/// Asked for by the page "Status".
const VERSIONS: [&str; 2] = ["mpv-version", "ffmpeg-version"];
/// Where the mouse is in the window of mpv.
const MOUSE: &str = "mouse-pos";
/// The keys there: all of them are told to this program, mpv itself does nothing with them.
const OWN_KEYS: [&str; 7] =
    ["UNMAPPED", "MBTN_LEFT", "MBTN_LEFT_DBL", "WHEEL_UP", "WHEEL_DOWN", "MOUSE_LEAVE", "CLOSE_WIN"];
const SPEEDS: [f64; 11] = [0.25, 0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 4.0];

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// What is open; `None`: the start page.
    pub file: Option<String>,
    pub paused: bool,
    /// The last picture is shown, there is nothing more to play.
    pub ended: bool,
    pub position: f64,
    /// 0: not known (live streams).
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    /// Why the last file could not be played (English, from mpv).
    pub error: Option<String>,
    /// So many files could not be played until now.
    pub failures: usize,
    /// So many files were opened until now.
    pub loads: usize,
    /// It has begun with a file, but does not know yet what is in it.
    pub opening: bool,
    /// The title that a page gives its video.
    pub page_title: Option<String>,
    /// What yt-dlp has told about where the video is; nothing if it was not needed.
    pub page: Option<crate::live::Page>,
    pub tracks: Vec<Track>,
    /// The same with everything that mpv tells of them (JSON), for the window with the information.
    pub streams: String,
    pub chapters: Vec<Chapter>,
    /// The one that is played now.
    pub chapter: Option<usize>,
    pub outputs: Vec<Output>,
    /// The sound device that was asked for.
    pub output: String,
    pub audio_delay: f64,
    pub subtitle_delay: f64,
    pub subtitles_shown: bool,
    /// The values of `DETAILS`.
    pub details: BTreeMap<String, String>,
}

impl Default for State {
    fn default() -> State {
        State {
            file: None,
            paused: false,
            ended: false,
            position: 0.0,
            duration: 0.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            error: None,
            failures: 0,
            loads: 0,
            opening: false,
            page_title: None,
            page: None,
            tracks: Vec::new(),
            streams: String::new(),
            chapters: Vec::new(),
            chapter: None,
            outputs: Vec::new(),
            output: "auto".into(),
            audio_delay: 0.0,
            subtitle_delay: 0.0,
            subtitles_shown: true,
            details: BTreeMap::new(),
        }
    }
}

impl State {
    /// The sound goes to the amplifier as it is: neither its volume nor its speed can be changed here.
    pub fn untouched_sound(&self) -> bool {
        self.detail("audio-out-params/format").starts_with("spdif")
    }

    /// Nothing but sound, perhaps with a picture of its cover.
    pub fn is_music(&self) -> bool {
        self.file.is_some() && !self.tracks.is_empty() && !self.tracks.iter().any(Track::is_film)
    }

    pub fn has_cover(&self) -> bool {
        self.tracks.iter().any(Track::is_cover)
    }

    pub fn detail(&self, name: &str) -> &str {
        self.details.get(name).map(String::as_str).unwrap_or_default()
    }

    pub fn chosen(&self, kind: Kind) -> Option<&Track> {
        self.tracks.iter().find(|track| track.is(kind) && track.is_main())
    }

    /// Takes over what mpv tells.
    fn take(&mut self, event: Event) {
        match event {
            Event::Text(name, value) => match name.as_str() {
                "path" => {
                    if value.is_none() {
                        (self.opening, self.page_title) = (false, None);
                        (self.position, self.duration, self.ended) = (0.0, 0.0, false);
                    }
                    self.file = value;
                }
                // (Properties without a value come as a text.)
                "time-pos" => self.position = 0.0,
                "duration" => self.duration = 0.0,
                "eof-reached" => self.ended = false,
                PAGE => {
                    let told = value.as_deref().and_then(told_of_page);
                    self.page_title = told.as_ref().and_then(title_of_page);
                    self.page = told.as_ref().map(crate::live::page);
                }
                "track-list" => {
                    self.tracks = list(value.as_deref());
                    self.streams = value.unwrap_or_default();
                }
                "chapter-list" => self.chapters = list(value.as_deref()),
                // (-1: before the first one.)
                "chapter" => self.chapter = value.and_then(|value| value.parse().ok()),
                "audio-device-list" => self.outputs = list(value.as_deref()),
                "audio-device" => self.output = value.unwrap_or_default(),
                name if DETAILS.contains(&name) || VERSIONS.contains(&name) || name == BARS => {
                    match value {
                        Some(value) => self.details.insert(name.into(), value),
                        None => self.details.remove(name),
                    };
                }
                _ => {}
            },
            Event::Number(name, Some(value)) => match name.as_str() {
                "time-pos" => self.position = value,
                "duration" => self.duration = value,
                "volume" => self.volume = value,
                "speed" => self.speed = value,
                "audio-delay" => self.audio_delay = value,
                "sub-delay" => self.subtitle_delay = value,
                _ => {}
            },
            Event::Flag(name, Some(value)) => match name.as_str() {
                "pause" => self.paused = value,
                "mute" => self.muted = value,
                "sub-visibility" => self.subtitles_shown = value,
                "eof-reached" => self.ended = value,
                _ => {}
            },
            Event::Started => {
                (self.error, self.opening, self.page_title, self.page) = (None, true, None, None);
            }
            Event::Loaded => {
                self.loads += 1;
                self.opening = false;
            }
            Event::Failed(reason) => {
                self.opening = false;
                self.error = Some(reason);
                self.failures += 1;
            }
            _ => {}
        }
    }
}

/// The jumps while the slider is dragged: only one at a time is on the way, the newest wish follows it.
#[derive(Default)]
struct Dragging {
    sent: Option<Instant>,
    next: Option<f64>,
}

impl Dragging {
    /// The place to jump to now, if there is any.
    fn wish(&mut self, to: f64, now: Instant) -> Option<f64> {
        // (After a second it is not waited for any more.)
        if self.sent.is_some_and(|sent| now - sent < Duration::from_secs(1)) {
            self.next = Some(to);
            return None;
        }
        self.sent = Some(now);
        self.next = None;
        Some(to)
    }

    /// mpv shows the picture of the last jump.
    fn arrived(&mut self, now: Instant) -> Option<f64> {
        self.sent = None;
        let to = self.next.take()?;
        self.wish(to, now)
    }
}

/// What is done with the sound, also for an amplifier with an optical or coaxial cable.
#[derive(Default)]
struct Amplifier {
    passthrough: bool,
    encode: bool,
    /// Places around the head, for headphones.
    headphones: bool,
    sound: Sound,
    /// The equalizer for all videos.
    bands: Bands,
    /// What mpv has been told.
    filters: String,
}

/// Who chooses the subtitles of this file.
#[derive(Default)]
enum Subtitles {
    #[default]
    User,
    /// The program, and what it has taken so far.
    Automatic(Option<i64>),
}

type Tell = Box<dyn Fn(Vec<String>) + Send>;

pub struct Player {
    mpv: Mpv,
    /// Hears what is done in the window of mpv.
    tell: Mutex<Option<Tell>>,
    state: Mutex<State>,
    dragging: Mutex<Dragging>,
    painter: Painter,
    /// What to open as soon as there is something to draw into; `None`: there is.
    waiting: Mutex<Option<Option<String>>>,
    subtitles: Mutex<Subtitles>,
    amplifier: Mutex<Amplifier>,
    /// Which subtitles begin by themselves, and the two letters of the language that is preferred.
    rule: Mutex<(settings::Subtitles, String)>,
    /// The last file, for playing again after "Stop".
    last: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

impl Player {
    /// Starts mpv and the thread that listens to it.
    pub fn start(settings: &Settings, language: String) -> Result<Arc<Player>, String> {
        let volume = settings.volume.clamp(0.0, LOUDEST).to_string();
        let loudest = LOUDEST.to_string();
        // With both, the first track has to be known: see `fit_sound`.
        let encoding = settings.encode && !settings.passthrough;
        let filters = if settings.passthrough {
            String::new()
        } else {
            filters(settings.headphones && !encoding, &settings.sound, &settings.bands, encoding)
        };
        let decoder = crate::decoder::option(&settings.decoder, false);
        let subtitles = settings.subtitle_look.options();
        let place = settings.subtitle_look.options_for_place();
        // (For trials: "name=value name=value".)
        let extra = std::env::var("EXOMOTION_MPV_OPTIONS").unwrap_or_default();
        let log = std::env::var("EXOMOTION_MPV_LOG").unwrap_or_default();
        let mut options = vec![
            // The own settings of the user for mpv are for his mpv.
            ("config", "no"),
            ("terminal", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            // Its own small programs for keys and texts on the picture: all of that is done by our window.
            ("load-stats-overlay", "no"),
            ("load-console", "no"),
            ("load-select", "no"),
            ("load-positioning", "no"),
            ("load-commands", "no"),
            ("load-auto-profiles", "no"),
            ("input-default-bindings", "no"),
            ("vo", "libmpv"),
            ("hwdec", decoder.as_str()),
            // The media keys come to this program (src/media_keys.rs), also when mpv has a window of its own.
            ("input-media-keys", "no"),
            // (In a program mpv does not listen to the keyboard by itself.)
            ("input-vo-keyboard", "yes"),
            ("media-controls", "no"),
            ("title", "ExoMotion"),
            ("idle", "yes"),
            // At the end the last picture stays.
            ("keep-open", "yes"),
            ("volume-max", loudest.as_str()),
            ("volume", volume.as_str()),
            // Without a sound device the video is played all the same.
            ("audio-fallback-to-null", "yes"),
            ("audio-client-name", "ExoMotion"),
            // Subtitles in files of their own, beside the video or in the usual folders. Which one begins is decided in
            // `choose_subtitles`.
            ("sub-auto", "fuzzy"),
            (
                "sub-file-paths",
                if cfg!(windows) {
                    "subs;subtitles;felirat"
                } else {
                    "subs:Subs:subtitles:Subtitles:felirat"
                },
            ),
            ("sid", "no"),
            // Pages of video sites, with the yt-dlp of the system (src/web.rs).
            ("ytdl", "yes"),
            ("audio-spdif", spdif(settings.passthrough)),
            ("af", filters.as_str()),
        ];
        options.extend(subtitles.iter().map(|(name, value)| (*name, value.as_str())));
        options.extend(place.iter().map(|(name, value)| (*name, value.as_str())));
        options.extend(extra.split_whitespace().filter_map(|option| option.split_once('=')));
        if !settings.audio_device.is_empty() {
            options.push(("audio-device", &settings.audio_device));
        }
        if !log.is_empty() {
            options.push(("log-file", &log));
        }
        let mpv = Mpv::start(&options)?;
        let texts = ["path", "track-list", "chapter-list", "chapter", "audio-device-list", "audio-device"];
        mpv.observe(
            &[&texts[..], &DETAILS, &[MOUSE]].concat(),
            &["time-pos", "duration", "volume", "speed", "audio-delay", "sub-delay"],
            &["pause", "mute", "eof-reached", "sub-visibility"],
        );
        let player = Arc::new(Player::with(mpv, settings, language, filters.clone()));
        let listening = player.clone();
        let listen = move || loop {
            match listening.mpv.wait() {
                Event::Over => return listening.painter.end(),
                Event::Shown => {
                    let next = lock(&listening.dragging).arrived(Instant::now());
                    if let Some(to) = next {
                        listening.jump_near(to);
                    }
                }
                Event::Message(words) => listening.tell(words),
                Event::Text(name, Some(place)) if name == MOUSE => {
                    listening.tell(vec!["mouse".into(), place])
                }
                event => {
                    if let Event::Text(name, value) = &event {
                        if let Some(at) = SAYS.iter().position(|own| own == name) {
                            listening.painter.says(at == 1, value.as_deref().unwrap_or_default());
                        }
                    }
                    if event == Event::Started {
                        *lock(&listening.subtitles) = Subtitles::Automatic(None);
                    }
                    let what = match &event {
                        Event::Text(name, Some(_)) => name.clone(),
                        _ => String::new(),
                    };
                    let loaded = event == Event::Loaded;
                    lock(&listening.state).take(event);
                    if loaded && listening.state().file.is_some_and(|file| crate::web::is_page(&file)) {
                        listening.mpv.ask(PAGE);
                    }
                    match what.as_str() {
                        "track-list" => {
                            listening.choose_subtitles();
                            listening.fit_sound();
                        }
                        "audio-device-list" | "audio-device" => listening.find_output(),
                        _ => {}
                    }
                }
            }
        };
        std::thread::Builder::new().name("mpv events".into()).spawn(listen).map_err(|err| err.to_string())?;
        let painting = player.clone();
        let paint = move || painting.paint();
        std::thread::Builder::new().name("subtitles".into()).spawn(paint).map_err(|err| err.to_string())?;
        Ok(player)
    }

    /// mpv is missing: nothing can be played, but there is a window with its bars, settings and all the rest.
    pub fn without_mpv(settings: &Settings, language: String) -> Arc<Player> {
        let player = Player::with(Mpv::missing(), settings, language, String::new());
        // (Otherwise mpv tells it. It is saved at the end.)
        lock(&player.state).volume = settings.volume;
        Arc::new(player)
    }

    fn with(mpv: Mpv, settings: &Settings, language: String, filters: String) -> Player {
        Player {
            mpv,
            tell: Mutex::default(),
            state: Mutex::default(),
            dragging: Mutex::default(),
            painter: Painter::default(),
            waiting: Mutex::new(Some(None)),
            subtitles: Mutex::default(),
            amplifier: Mutex::new(Amplifier {
                passthrough: settings.passthrough,
                encode: settings.encode,
                headphones: settings.headphones,
                sound: settings.sound.clone(),
                bands: settings.bands,
                filters,
            }),
            rule: Mutex::new((settings.subtitles, language)),
            last: Mutex::default(),
        }
    }

    /// `false`: mpv is missing.
    pub fn is_usable(&self) -> bool {
        !self.mpv.is_missing()
    }

    pub fn mpv(&self) -> &Mpv {
        &self.mpv
    }

    fn tell(&self, words: Vec<String>) {
        if let Some(tell) = &*lock(&self.tell) {
            tell(words);
        }
    }

    /// Called by the thread that listens to mpv.
    pub fn on_own_window(&self, tell: Tell) {
        *lock(&self.tell) = Some(tell);
    }

    /// The picture goes into a window of mpv that fills the monitor (empty: the one that mpv takes).
    pub fn to_own_window(&self, monitor: &str) {
        let keys: Vec<String> = OWN_KEYS.iter().map(|key| format!("{key} script-binding main/key")).collect();
        self.mpv.command(&["define-section", "exomotion", &keys.join("\n"), "force"]);
        self.mpv.command(&["enable-section", "exomotion"]);
        self.mpv.set("fs-screen-name", monitor);
        self.mpv.set("fullscreen", "yes");
        self.mpv.set("vo", "gpu-next");
    }

    pub fn back_from_own_window(&self) {
        self.mpv.command(&["osd-overlay", "1", "none", ""]);
        self.mpv.command(&["disable-section", "exomotion"]);
        self.mpv.set("vo", "libmpv");
        self.mpv.set("fullscreen", "no");
    }

    pub fn state(&self) -> State {
        lock(&self.state).clone()
    }

    /// The window can show pictures now: what was opened until then begins.
    pub fn can_draw(&self) {
        // (Not in one line: `open` asks for the same lock.)
        let waited = lock(&self.waiting).take();
        if let Some(Some(file)) = waited {
            self.open(&file);
        }
    }

    pub fn open(&self, file: &str) {
        self.open_at(file, 0.0);
    }

    /// `at`: in seconds.
    pub fn open_at(&self, file: &str, at: f64) {
        *lock(&self.last) = Some(file.into());
        if let Some(waiting) = &mut *lock(&self.waiting) {
            *waiting = Some(file.into());
            return;
        }
        self.mpv.set("pause", "no");
        // These belong to one file, not to the next one.
        let own = "sid=no,secondary-sid=no,aid=auto,audio-delay=0,sub-delay=0,ab-loop-a=no,ab-loop-b=no";
        let own = if at > 0.0 { format!("{own},start={at:.1}") } else { own.into() };
        self.mpv.command(&["loadfile", file, "replace", "-1", &own]);
    }

    /// The same once more from the beginning.
    pub fn again(&self) {
        self.mpv.command(&["seek", "0", "absolute"]);
        self.mpv.set("pause", "no");
    }

    /// Play or pause; at the end from the beginning, after "Stop" the last file again.
    pub fn toggle(&self) {
        let state = self.state();
        if state.file.is_none() {
            let last = lock(&self.last).clone();
            if let Some(last) = last {
                self.open(&last);
            }
        } else if state.ended {
            self.again();
        } else {
            self.mpv.set("pause", if state.paused { "no" } else { "yes" });
        }
    }

    /// The file that was opened last, also when it could not be played.
    pub fn last(&self) -> Option<String> {
        lock(&self.last).clone()
    }

    /// Every file begins without subtitles (see `open`). mpv finds the files beside the video later than the tracks inside, and
    /// one after the other. So this is asked at every change of the list, until the user chooses himself.
    fn choose_subtitles(&self) {
        let (rule, language) = lock(&self.rule).clone();
        let chosen = first_subtitle(&self.state().tracks, &language, rule);
        let mut subtitles = lock(&self.subtitles);
        if let (Subtitles::Automatic(taken), Some(id)) = (&mut *subtitles, chosen) {
            if *taken != Some(id) {
                *taken = Some(id);
                self.mpv.set("sid", &id.to_string());
            }
        }
    }

    /// Counts from the next file on.
    pub fn set_subtitle_rule(&self, rule: settings::Subtitles, language: String) {
        *lock(&self.rule) = (rule, language);
    }

    /// What the settings and the sound track ask of the sound for the amplifier.
    fn fit_sound(&self) {
        let state = self.state();
        // (No sound track is chosen yet: wait for it.)
        let Some(track) = state.chosen(Kind::Audio) else { return };
        let ready = track.is_for_amplifier();
        let mut amplifier = lock(&self.amplifier);
        // What goes to the amplifier as it is cannot be changed on its way.
        let wanted = if amplifier.passthrough && ready {
            String::new()
        } else {
            let headphones = amplifier.headphones && !amplifier.encode;
            filters(headphones, &amplifier.sound, &amplifier.bands, amplifier.encode)
        };
        if amplifier.filters != wanted {
            self.mpv.set("af", &wanted);
            amplifier.filters = wanted;
        }
    }

    pub fn set_headphones(&self, on: bool) {
        lock(&self.amplifier).headphones = on;
        self.fit_sound();
    }

    pub fn set_evenly(&self, evenly: crate::sound::Evenly) {
        for (name, value) in evenly.options() {
            self.mpv.set(name, value);
        }
    }

    pub fn set_sound(&self, sound: &Sound, bands: &Bands) {
        let mut amplifier = lock(&self.amplifier);
        if amplifier.sound == *sound && amplifier.bands == *bands {
            return;
        }
        (amplifier.sound, amplifier.bands) = (sound.clone(), *bands);
        drop(amplifier);
        self.fit_sound();
    }

    /// (Their place is set with `place_subtitles`: it also depends on what lies over the picture.)
    pub fn set_subtitle_look(&self, look: &SubtitleLook) {
        for (name, value) in look.options().into_iter().filter(|(name, _)| *name != "sub-pos") {
            self.mpv.set(name, &value);
        }
        for (name, value) in look.options_for_place() {
            self.mpv.set(name, &value);
        }
    }

    /// `spacing`: between two lines, in pixels.
    pub fn place_subtitles(&self, place: i32, spacing: f64) {
        self.mpv.set("sub-pos", &place.to_string());
        self.mpv.set("sub-line-spacing", &format!("{spacing:.1}"));
    }

    /// What src/painter.rs draws.
    pub fn show_subtitles(&self, scene: Scene) {
        self.painter.show(scene);
    }

    /// A thread of its own, until mpv ends.
    fn paint(&self) {
        let (mut shown, mut known) = (None, HashMap::<(String, Size), f64>::new());
        let mut width = |line: &str, size: &Size| {
            let key = (line.to_string(), size.clone());
            if let Some(wide) = known.get(&key) {
                return Some(*wide);
            }
            let wide = self.mpv.width(line, size)?;
            if known.len() > 200 {
                known.clear();
            }
            known.insert(key, wide);
            Some(wide)
        };
        while let Some(new) = self.painter.wait(&mut width) {
            let (lines, size) = &new;
            let kind = if lines.is_empty() { "none" } else { "ass-events" };
            if shown.as_ref() != Some(&new) {
                self.mpv.command(&["osd-overlay", "2", kind, lines, &size.0, &size.1, "0", "no", "no"]);
                shown = Some(new);
            }
        }
    }

    /// A short text at the upper right of the picture, in the look of the subtitles.
    pub fn write_in_picture(&self, text: &str) {
        self.mpv.command(&["show-text", text, "350"]);
    }

    /// Subtitles in a second language, at the upper edge. `id`: the number of a track, or "no".
    pub fn set_second_subtitle(&self, id: &str) {
        self.mpv.set("secondary-sid", id);
        self.mpv.set("secondary-sub-visibility", "yes");
    }

    /// The device of the settings is not there today (switched off, unplugged): then the one of the system, not silence.
    fn find_output(&self) {
        let state = self.state();
        let there = |name: &str| state.outputs.iter().any(|output| output.name == name);
        if !state.outputs.is_empty() && !state.output.is_empty() && !there(&state.output) {
            self.set_output("auto");
        }
    }

    pub fn set_output(&self, name: &str) {
        self.mpv.set("audio-device", name);
    }

    /// `id`: the number of a track, or "no".
    pub fn set_track(&self, kind: Kind, id: &str) {
        let name = match kind {
            Kind::Video => "vid",
            Kind::Audio => "aid",
            Kind::Subtitle => "sid",
        };
        self.mpv.set(name, id);
        if kind == Kind::Subtitle {
            *lock(&self.subtitles) = Subtitles::User;
            self.mpv.set("sub-visibility", "yes");
        }
    }

    /// The next track of this kind; for subtitles "none" is one of them. Gives its name, `None`: none.
    pub fn next_track(&self, kind: Kind) -> Option<String> {
        let state = self.state();
        let tracks: Vec<&Track> = state.tracks.iter().filter(|track| track.is(kind)).collect();
        let next = match tracks.iter().position(|track| track.is_main()) {
            Some(now) if now + 1 < tracks.len() => Some(tracks[now + 1]),
            Some(_) if kind == Kind::Subtitle => None,
            _ => tracks.first().copied(),
        };
        self.set_track(kind, &next.map_or("no".into(), |track| track.id.to_string()));
        next.map(Track::name)
    }

    /// Adds a file with subtitles or sound to the video and takes it.
    pub fn add(&self, kind: Kind, file: &str) {
        self.mpv.command(&[if kind == Kind::Audio { "audio-add" } else { "sub-add" }, file, "select"]);
        if kind == Kind::Subtitle {
            *lock(&self.subtitles) = Subtitles::User;
            self.mpv.set("sub-visibility", "yes");
        }
    }

    /// Hides the subtitles or shows them again; gives whether they are seen now.
    pub fn toggle_subtitles(&self) -> bool {
        let shown = !self.state().subtitles_shown;
        lock(&self.state).subtitles_shown = shown;
        self.mpv.set("sub-visibility", if shown { "yes" } else { "no" });
        shown
    }

    /// Later (positive) or earlier; `None`: as in the file. Gives the new delay in seconds.
    pub fn change_delay(&self, kind: Kind, by: Option<f64>) -> f64 {
        let mut state = lock(&self.state);
        let delay = if kind == Kind::Audio { &mut state.audio_delay } else { &mut state.subtitle_delay };
        // (Whole milliseconds, otherwise three steps are 0.15000000000000002.)
        *delay = by.map_or(0.0, |by| ((*delay + by) * 1000.0).round() / 1000.0);
        let delay = *delay;
        drop(state);
        self.mpv.set(if kind == Kind::Audio { "audio-delay" } else { "sub-delay" }, &delay.to_string());
        delay
    }

    /// Takes hold at once: the sound track is opened again.
    pub fn set_passthrough(&self, on: bool) {
        lock(&self.amplifier).passthrough = on;
        self.mpv.set("audio-spdif", spdif(on));
        self.fit_sound();
        let now = self.state().chosen(Kind::Audio).map(|track| track.id.to_string());
        if let Some(now) = now {
            self.mpv.set("aid", "no");
            self.mpv.set("aid", &now);
        }
    }

    pub fn set_encode(&self, on: bool) {
        lock(&self.amplifier).encode = on;
        self.fit_sound();
    }

    /// One picture on or back; the video stands still then.
    pub fn step(&self, forward: bool) {
        self.mpv.command(&[if forward { "frame-step" } else { "frame-back-step" }]);
    }

    pub fn change_chapter(&self, by: i32) {
        self.mpv.command(&["add", "chapter", &by.to_string()]);
    }

    pub fn set_chapter(&self, number: usize) {
        self.mpv.set("chapter", &number.to_string());
    }

    pub fn play(&self) {
        self.mpv.set("pause", "no");
    }

    pub fn pause(&self) {
        self.mpv.set("pause", "yes");
    }

    pub fn stop(&self) {
        self.mpv.command(&["stop"]);
    }

    /// Short jumps hit the second exactly; long ones go to the nearest key picture, which is faster in large files. Beyond the
    /// end: to the last picture.
    pub fn jump(&self, seconds: f64) {
        let state = self.state();
        if state.duration > 0.0 && state.position + seconds >= state.duration {
            return self.go_to(state.duration);
        }
        let how = if seconds.abs() <= 10.0 { "relative+exact" } else { "relative+keyframes" };
        self.mpv.command(&["seek", &seconds.to_string(), how]);
    }

    fn jump_near(&self, to: f64) {
        self.mpv.command(&["seek", &to.to_string(), "absolute+keyframes"]);
    }

    /// The slider is being dragged.
    pub fn drag(&self, to: f64) {
        let now = lock(&self.dragging).wish(to, Instant::now());
        if let Some(to) = now {
            self.jump_near(to);
        }
    }

    /// The slider was let go.
    pub fn go_to(&self, to: f64) {
        *lock(&self.dragging) = Dragging::default();
        self.mpv.command(&["seek", &to.to_string(), "absolute+exact"]);
    }

    pub fn set_volume(&self, percent: f64) {
        if !self.is_usable() {
            return;
        }
        let percent = percent.clamp(0.0, LOUDEST).round();
        // Counted on from here, also when the wheel is faster than mpv.
        let mut state = lock(&self.state);
        (state.volume, state.muted) = (percent, false);
        drop(state);
        self.mpv.set("volume", &percent.to_string());
        self.mpv.set("mute", "no");
    }

    pub fn change_volume(&self, by: f64) {
        self.set_volume(self.state().volume + by);
    }

    pub fn toggle_mute(&self) {
        if !self.is_usable() {
            return;
        }
        let mut state = lock(&self.state);
        state.muted = !state.muted;
        self.mpv.set("mute", if state.muted { "yes" } else { "no" });
    }

    /// What is around the video.
    pub fn set_canvas(&self, red: u8, green: u8, blue: u8) {
        self.mpv.set("background-color", &format!("#{red:02X}{green:02X}{blue:02X}"));
    }

    pub fn set_speed(&self, speed: f64) {
        lock(&self.state).speed = speed;
        self.mpv.set("speed", &speed.to_string());
    }

    pub fn change_speed(&self, faster: bool) {
        self.set_speed(next_speed(self.state().speed, faster));
    }
}

/// (Not with headphones that are none: an amplifier does its own.)
fn filters(headphones: bool, sound: &Sound, bands: &Bands, dolby_digital: bool) -> String {
    let others = sound.filters(bands, dolby_digital);
    match (headphones, others.is_empty()) {
        (false, _) => others,
        (true, true) => crate::sound::for_headphones(),
        (true, false) => format!("{},{others}", crate::sound::for_headphones()),
    }
}

/// What the amplifier unpacks itself. (Of DTS-HD the DTS inside is sent.)
fn spdif(on: bool) -> &'static str {
    if on {
        "ac3,dts"
    } else {
        ""
    }
}

/// What yt-dlp has told (JSON; perhaps once more packed as a text).
fn told_of_page(json: &str) -> Option<serde_json::Value> {
    let mut told: serde_json::Value = serde_json::from_str(json).ok()?;
    if let Some(inside) = told.as_str() {
        told = serde_json::from_str(inside).ok()?;
    }
    told.is_object().then_some(told)
}

fn title_of_page(told: &serde_json::Value) -> Option<String> {
    let title = told.get("title")?.as_str()?.trim();
    (!title.is_empty()).then(|| title.to_string())
}

fn next_speed(now: f64, faster: bool) -> f64 {
    let next = if faster {
        SPEEDS.into_iter().find(|speed| *speed > now + 0.001)
    } else {
        SPEEDS.into_iter().rev().find(|speed| *speed < now - 0.001)
    };
    next.unwrap_or(now)
}

/// 3:07, 1:02:03
pub fn clock(seconds: f64) -> String {
    let all = if seconds.is_finite() { seconds.max(0.0) as u64 } else { 0 };
    match all / 3600 {
        0 => format!("{}:{:02}", all / 60, all % 60),
        hours => format!("{hours}:{:02}:{:02}", all / 60 % 60, all % 60),
    }
}

/// "00:15 / 1:30:20": where one is, written in the picture.
pub fn place(position: f64, duration: f64) -> String {
    let long = |seconds: f64| {
        let text = clock(seconds);
        if text.len() < 5 {
            format!("0{text}")
        } else {
            text
        }
    };
    if duration > 0.0 {
        format!("{} / {}", long(position), long(duration))
    } else {
        long(position)
    }
}

/// What was typed for a time: "90" (seconds), "1:30", "1:02:03", the seconds also with a fraction.
pub fn seconds(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut all = 0.0;
    for (at, part) in parts.iter().enumerate() {
        let number: f64 = part.trim().replace(',', ".").parse().ok()?;
        // Only the last one may have a fraction, only the first one more than 59.
        let whole = at + 1 == parts.len() || number.fract() == 0.0;
        if !number.is_finite() || number < 0.0 || !whole || (at > 0 && number >= 60.0) {
            return None;
        }
        all = all * 60.0 + number;
    }
    Some(all)
}

impl State {
    /// What is played, for people: the name of the file, or the title that a page gives its video.
    pub fn title(&self) -> String {
        let file = self.file.as_deref().unwrap_or_default();
        let title = self.page_title.as_deref().unwrap_or(self.detail("media-title"));
        // (Of a file: the title that is written in it, as in VLC. mpv gives the name of the file for `media-title` if there is none.)
        let written = self.detail("metadata/by-key/title").trim();
        if crate::web::is_address(file) && !title.is_empty() {
            title.into()
        } else if !crate::web::is_address(file) && !written.is_empty() {
            written.into()
        } else {
            name(file)
        }
    }
}

/// The name for the title bar: of a file its name, of an address the address.
pub fn name(file: &str) -> String {
    if file.contains("://") {
        return file.into();
    }
    Path::new(file).file_name().map_or_else(|| file.into(), |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_one_is() {
        assert_eq!(place(15.4, 5420.0), "00:15 / 1:30:20");
        assert_eq!(place(754.0, 0.0), "12:34");
    }

    #[test]
    fn clock_has_hours_only_when_needed() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(187.9), "3:07");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(-1.0), "0:00");
        assert_eq!(clock(f64::NAN), "0:00");
    }

    #[test]
    fn times_can_be_typed_in_several_ways() {
        assert_eq!(seconds("90"), Some(90.0));
        assert_eq!(seconds(" 1:30 "), Some(90.0));
        assert_eq!(seconds("1:02:03,5"), Some(3723.5));
        assert_eq!(seconds("75:00"), Some(4500.0));
        for wrong in ["", "a", "1:75", "1:2:3:4", "-5", "1.5:00", "nan", "inf"] {
            assert_eq!(seconds(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn untouched_sound_is_known_by_its_format() {
        let mut state = State::default();
        assert!(!state.untouched_sound());
        state.take(Event::Text("audio-out-params/format".into(), Some("spdif-ac3".into())));
        assert!(state.untouched_sound());
        state.take(Event::Text("audio-out-params/format".into(), None));
        assert!(!state.untouched_sound());
    }

    #[test]
    fn name_of_files_and_addresses() {
        assert_eq!(name("/a/b/Őszi film 100%.mkv"), "Őszi film 100%.mkv");
        assert_eq!(name("https://example.org/a/live.m3u8"), "https://example.org/a/live.m3u8");
    }

    #[test]
    fn speed_goes_step_by_step_and_stops_at_the_ends() {
        assert_eq!(next_speed(1.0, true), 1.1);
        assert_eq!(next_speed(1.0, false), 0.9);
        assert_eq!(next_speed(4.0, true), 4.0);
        assert_eq!(next_speed(0.25, false), 0.25);
        // Between two steps.
        assert_eq!(next_speed(1.05, false), 1.0);
    }

    #[test]
    fn only_one_jump_is_on_the_way_while_dragging() {
        let (mut dragging, start) = (Dragging::default(), Instant::now());
        assert_eq!(dragging.wish(10.0, start), Some(10.0));
        assert_eq!(dragging.wish(20.0, start), None);
        assert_eq!(dragging.wish(30.0, start), None);
        // The newest one follows, not every one.
        assert_eq!(dragging.arrived(start), Some(30.0));
        assert_eq!(dragging.arrived(start), None);
        assert_eq!(dragging.wish(40.0, start), Some(40.0));
        // mpv does not answer: it goes on all the same.
        assert_eq!(dragging.wish(50.0, start + Duration::from_secs(2)), Some(50.0));
    }

    #[test]
    fn without_mpv_nothing_happens_and_the_volume_stays() {
        let settings = Settings { volume: 63.0, ..Settings::default() };
        let player = Player::without_mpv(&settings, "hu".into());
        assert!(!player.is_usable());
        player.can_draw();
        player.open("a.mkv");
        player.toggle();
        player.change_volume(5.0);
        player.toggle_mute();
        player.jump(10.0);
        let state = player.state();
        assert_eq!((state.file, state.volume, state.muted), (None, 63.0, false));
        assert_eq!(player.mpv().wait(), Event::Over);
    }

    #[test]
    fn state_follows_mpv() {
        let mut state = State::default();
        state.take(Event::Failed("unrecognized file format".into()));
        assert_eq!(state.error.as_deref(), Some("unrecognized file format"));
        state.take(Event::Started);
        state.take(Event::Text("path".into(), Some("/a.mkv".into())));
        state.take(Event::Number("time-pos".into(), Some(5.0)));
        state.take(Event::Number("duration".into(), Some(60.0)));
        state.take(Event::Flag("eof-reached".into(), Some(true)));
        assert_eq!(
            (state.error.clone(), state.position, state.duration, state.ended),
            (None, 5.0, 60.0, true)
        );
        assert_eq!(state.title(), "a.mkv");
        state.take(Event::Text("metadata/by-key/title".into(), Some("Autumn".into())));
        assert_eq!(state.title(), "Autumn");
        state.take(Event::Text("metadata/by-key/title".into(), None));
        // "Stop"
        state.take(Event::Text("path".into(), None));
        assert_eq!(state, State { failures: 1, ..State::default() });
        state.take(Event::Loaded);
        assert_eq!(state.loads, 1);
        state.take(Event::Text("path".into(), Some("https://example.org/v?x=1".into())));
        assert_eq!(state.title(), "https://example.org/v?x=1");
        state.take(Event::Text("media-title".into(), Some("A title".into())));
        assert_eq!(state.title(), "A title");
        state.take(Event::Text(PAGE.into(), Some(r#"{"id":"x","title":"Of the page"}"#.into())));
        assert_eq!(state.title(), "Of the page");
        let title = |json: &str| told_of_page(json).as_ref().and_then(title_of_page);
        assert_eq!(title(r#""{\"title\":\"Packed\"}""#).as_deref(), Some("Packed"));
        assert_eq!(title("ERROR"), None);
        state.take(Event::Started);
        assert_eq!(state.title(), "A title");
    }
}
