//! What the program remembers: `settings.toml`, and where everything else lies that it keeps: in two places, for the settings and for the data, which the user can
//! choose (the page "Storage"; exocommon/docs/new-in-0.8.0.md, the same for all Exo programs).
use crate::look::Look;
use crate::playlist::Repeat;
use crate::skin::{Colors, OwnColors, Rgb};
use crate::sound::{Bands, Sound};
use crate::subtitles::SubtitleLook;
use crate::talk_remote::Ways;
use exocommon::storage::{Base, Kind, Old, Program, Storage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

pub const LANGUAGES: [&str; 3] = ["hu", "de", "en"];
/// In the order of `AppIcons` in ui/settings.slint and of `PICTURES` in src/app/options.rs; the first one is the usual one.
pub const ICONS: [&str; 8] = [
    "viewfinder-record",
    "viewfinder-record-green",
    "viewfinder-record-dark",
    "viewfinder-play",
    "motion-trail",
    "speed-lines",
    "film-play",
    "ring-record",
];

/// The controls while they lie over the picture.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ControlsLook {
    /// As wide as the picture, at its lower edge. (Otherwise they float a little above it.)
    pub docked: bool,
    /// In percent.
    pub opacity: i32,
}

impl Default for ControlsLook {
    fn default() -> ControlsLook {
        ControlsLook { docked: false, opacity: 86 }
    }
}

/// The small box below the time beside the slider.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct CounterLook {
    /// "#rrggbb"; empty: a trace of the color of the text.
    pub color: String,
    /// In percent.
    pub opacity: i32,
    pub round: i32,
}

impl Default for CounterLook {
    fn default() -> CounterLook {
        CounterLook { color: String::new(), opacity: 12, round: 6 }
    }
}

/// Which subtitles begin by themselves.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Subtitles {
    /// Those in a file beside the video. (The owner, 2026-12-26: as in VLC.)
    #[default]
    Beside,
    /// Without such a file those that the video itself marks.
    Marked,
    Never,
}

impl From<i32> for Subtitles {
    fn from(number: i32) -> Subtitles {
        match number {
            1 => Subtitles::Marked,
            2 => Subtitles::Never,
            _ => Subtitles::Beside,
        }
    }
}

/// A video was left in the middle: what happens when it is opened again. (The owner, 2026-12-26: it asks.)
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoOn {
    #[default]
    Ask,
    ByItself,
    Never,
}

impl From<i32> for GoOn {
    fn from(number: i32) -> GoOn {
        match number {
            1 => GoOn::ByItself,
            2 => GoOn::Never,
            _ => GoOn::Ask,
        }
    }
}

/// The colours of the user: one that cannot be read is as if it was not there. (Else all the settings could not be read.)
fn own_colors<'de, D: serde::Deserializer<'de>>(from: D) -> Result<BTreeMap<String, OwnColors>, D::Error> {
    type Names = BTreeMap<String, String>;
    let all = BTreeMap::<String, BTreeMap<String, Names>>::deserialize(from)?;
    let read = |looks: &BTreeMap<String, Names>, look: &str| {
        let color = |name: &str| Rgb::typed(looks.get(look)?.get(name)?);
        let (window, text, field, button) = (color("window"), color("text"), color("field"), color("button"));
        let (accent, border, canvas) = (color("accent"), color("border"), color("canvas"));
        Colors { window, text, field, button, accent, border, canvas }
    };
    let own = |looks: &BTreeMap<String, Names>| OwnColors {
        light: read(looks, "light"),
        dark: read(looks, "dark"),
    };
    Ok(all.iter().map(|(skin, looks)| (skin.clone(), own(looks))).collect())
}

/// The names of the folders of plugins.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Plugins {
    /// Foreign ones that the user has switched on.
    pub on: Vec<String>,
    /// Those of this project that were switched off.
    pub off: Vec<String>,
}

/// The usual one: Hungarian, many series. (The owner, 2026-12-27: it can be changed, because websites come and go.)
pub const SUBTITLE_SITE: &str = "https://feliratok.eu/index.php?search={}";

/// The remote control for phones.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Remote {
    pub on: bool,
    pub port: u16,
    /// Empty: everybody in the own network may.
    pub code: String,
    /// It was on before: then an empty code is meant.
    pub known: bool,
    pub ways: Ways,
}

impl Default for Remote {
    fn default() -> Remote {
        Remote { on: false, port: 8010, code: String::new(), known: false, ways: Ways::default() }
    }
}

/// What was chosen for cutting, and beside the list of the window that converts.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Cutting {
    /// To the picture, not only to the key picture before.
    pub exact: bool,
    /// All parts in one file.
    pub together: bool,
    /// Of a folder also what is in the folders below.
    pub below: bool,
}

impl Default for Cutting {
    fn default() -> Cutting {
        Cutting { exact: false, together: true, below: true }
    }
}

/// What was chosen in the window of the recorder.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Recorder {
    /// The sound of the computer.
    pub computer: bool,
    pub microphone: bool,
    /// As Windows calls it; empty: the usual one.
    pub microphone_id: String,
    /// The camera that was chosen last. (Not whether it was on: it never goes on by itself.)
    pub camera_id: String,
    /// Of a window only what its program plays.
    pub only_program: bool,
    pub pointer: bool,
    /// A ring shows where the mouse is clicked.
    pub clicks: bool,
    /// So many seconds before it begins.
    pub countdown: i32,
    /// So many of the last minutes are kept, once that is switched on.
    pub keep: i32,
    pub mp4: bool,
    pub fps: i32,
    /// 0 small files, 1 good, 2 very good.
    pub quality: i32,
}

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            computer: true,
            microphone: false,
            microphone_id: String::new(),
            camera_id: String::new(),
            only_program: false,
            pointer: true,
            clicks: false,
            countdown: 3,
            keep: 5,
            mp4: false,
            fps: 60,
            quality: 1,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    /// The mode "Only the video".
    pub only_video: bool,
    pub volume: f64,
    /// The sound device by the name of mpv; empty: the one of the system.
    pub audio_device: String,
    /// Dolby Digital and DTS go to the amplifier as they are (optical or coaxial cable).
    pub passthrough: bool,
    /// Other sound with more than two channels becomes Dolby Digital for it.
    pub encode: bool,
    /// The other files of the folder come into the list.
    pub with_folder: bool,
    pub list_open: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Two letters; empty: the one of the system.
    pub language: String,
    /// 0 as the system, 1 light, 2 dark.
    pub appearance: i32,
    /// The size of the texts in all windows (exocommon::LETTERS).
    pub letters: i32,
    /// The buttons below the picture in their order (src/toolbar.rs); empty: the usual ones.
    pub bar: Vec<String>,
    /// The bars above the picture, and the buttons of the icon bar; empty: the usual ones.
    pub menu_bar: bool,
    pub icon_bar: bool,
    pub icons: Vec<String>,
    /// How they are arranged: one of `toolbar::LAYOUTS`; empty: the usual way.
    pub layout: String,
    /// An icon beside the clock, and messages of the desktop.
    pub tray: bool,
    /// Closing the window leaves the program there. (The owner, 2026-12-31: usually not.)
    pub tray_stays: bool,
    /// One of `exocommon::tray::LOOKS`.
    pub tray_look: String,
    pub notify: bool,
    pub headphones: bool,
    /// Who unpacks the video (src/decoder.rs).
    pub decoder: String,
    /// Linux: the window is drawn without the graphics card, too. Counts from the next start on.
    pub draw_by_processor: bool,
    pub hdr_output: crate::hdr::Output,
    pub evenly: crate::sound::Evenly,
    /// Another website for subtitles: a button opens it in the browser, `{}` becomes the name of the film. Empty: no button.
    pub subtitle_site: String,
    /// The name of its folder or zip file (src/app/skins.rs); empty: none.
    pub skin: String,
    /// Whose icons the windows have: empty those of the skin, "*own" ours, else the name of another skin.
    pub icons_of: String,
    /// One of `ICONS`.
    pub icon: String,
    pub subtitles: Subtitles,
    /// A second start hands its files to the window that is there. Asked with `is_alone`.
    pub one_window: bool,
    pub go_on: GoOn,
    /// Of the videos on web pages: at most so many lines, 0: the best there is, -1: only the sound.
    pub quality: i32,
    /// The equalizer for all videos.
    pub bands: Bands,
    /// The sound of a video without settings of its own.
    pub sound: Sound,
    pub subtitle_look: SubtitleLook,
    pub controls: ControlsLook,
    pub counter: CounterLook,
    pub recorder: Recorder,
    pub remote: Remote,
    pub cutting: Cutting,
    /// How videos are converted.
    pub convert: crate::talk_cutter::Wishes,
    pub plugins: Plugins,
    /// Colours that the user has put in the place of those of a skin: for each skin (its folder; empty: without one).
    #[serde(
        rename = "own-colors",
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "own_colors"
    )]
    pub own_colors: BTreeMap<String, OwnColors>,
    /// How a video without a look of its own is shown. (This and the keys are the last ones: tables of their own in the file.)
    pub look: Look,
    /// The keys that are not the usual ones.
    pub keys: BTreeMap<String, Vec<String>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            only_video: false,
            volume: 100.0,
            audio_device: String::new(),
            passthrough: false,
            encode: false,
            with_folder: true,
            list_open: false,
            shuffle: false,
            repeat: Repeat::Off,
            language: String::new(),
            appearance: 0,
            letters: exocommon::USUAL_LETTERS,
            bar: Vec::new(),
            menu_bar: true,
            icon_bar: true,
            icons: Vec::new(),
            layout: String::new(),
            tray: true,
            tray_stays: false,
            tray_look: exocommon::tray::LOOKS[0].into(),
            notify: true,
            headphones: false,
            decoder: crate::decoder::AUTOMATIC.into(),
            draw_by_processor: false,
            hdr_output: crate::hdr::Output::Automatic,
            evenly: crate::sound::Evenly::No,
            subtitle_site: SUBTITLE_SITE.into(),
            skin: String::new(),
            icons_of: String::new(),
            icon: ICONS[0].into(),
            subtitles: Subtitles::Beside,
            one_window: true,
            go_on: GoOn::Ask,
            quality: 0,
            bands: Bands::default(),
            sound: Sound::default(),
            subtitle_look: SubtitleLook::default(),
            controls: ControlsLook::default(),
            counter: CounterLook::default(),
            recorder: Recorder::default(),
            remote: Remote::default(),
            cutting: Cutting::default(),
            convert: crate::talk_cutter::Wishes::default(),
            plugins: Plugins::default(),
            own_colors: BTreeMap::new(),
            look: Look::default(),
            keys: BTreeMap::new(),
        }
    }
}

const WHAT: &[(Kind, &str, &str)] = &[
    (Kind::Settings, "settings.toml", "settings.toml"),
    (Kind::Settings, "plugins", "plugins"),
    (Kind::Settings, "skins", "skins"),
    (Kind::Data, "recent.txt", "recent.txt"),
    (Kind::Data, "memory.db", "memory.db"),
    (Kind::Data, "crash.txt", "crash.txt"),
    (Kind::Data, "mpv", "mpv"),
    (Kind::Data, "ffmpeg", "ffmpeg"),
    (Kind::Data, "tools", "tools"),
];
/// What this program keeps, and where it lay until 0.25. (The small programs for less noise are written anew when they are needed: src/noise.rs.)
static KEEPS: Program = Program {
    name: "motion",
    settings: &["settings.toml", "plugins", "skins"],
    data: &["recent.txt", "memory.db", "crash.txt", "mpv", "ffmpeg", "tools"],
    secret: &[],
    large: &["mpv", "ffmpeg", "tools"],
    models: &[],
    old: &[
        Old { base: Base::Program, folder: "exomotion-data", what: WHAT },
        Old { base: Base::Config, folder: "exomotion", what: WHAT },
        Old { base: Base::Data, folder: "exomotion", what: &[(Kind::Data, "tools", "tools")] },
    ],
};

/// Kept until the end: as long as it is there, another start sees that this one runs.
static STORAGE: OnceLock<Mutex<Storage>> = OnceLock::new();

/// At the start, before anything is opened. `again`: the one before this may not have ended yet.
pub fn open_storage(again: bool) {
    STORAGE.get_or_init(|| {
        // (For trials: not the settings of the user.)
        let trial = std::env::var_os("EXOMOTION_SETTINGS").filter(|path| !path.is_empty()).map(PathBuf::from);
        Mutex::new(match trial.as_ref().and_then(|file| file.parent()) {
            Some(folder) => Storage::in_one(&KEEPS, folder),
            None if again => Storage::open_again(&KEEPS, &mut |_, _| ()),
            None => Storage::open(&KEEPS),
        })
    });
}

/// `None`: it is not open (in a test).
pub fn storage() -> Option<MutexGuard<'static, Storage>> {
    Some(STORAGE.get()?.lock().unwrap_or_else(|err| err.into_inner()))
}

/// One of the names in `KEEPS`, or something that can be made anew.
fn file(kind: Kind, name: &str) -> Option<PathBuf> {
    Some(storage()?.file(kind, name)).filter(|path| path.is_absolute())
}

fn path() -> Option<PathBuf> {
    file(Kind::Settings, "settings.toml")
}

/// Beside the settings: what the user puts there himself.
pub fn own(name: &str) -> Option<PathBuf> {
    file(Kind::Settings, name)
}

pub fn data(name: &str) -> Option<PathBuf> {
    file(Kind::Data, name)
}

/// (A mistake may happen while the storage is being used: then nothing is waited for.)
pub fn crash_file() -> Option<PathBuf> {
    let storage = STORAGE.get()?.try_lock().ok()?;
    Some(storage.file(Kind::Data, "crash.txt"))
}

impl Settings {
    /// Never fails: what cannot be read is as if it was not there.
    pub fn load() -> Settings {
        let Some(text) = path().and_then(|path| std::fs::read_to_string(path).ok()) else {
            return Settings::default();
        };
        toml::from_str(&text).unwrap_or_else(|err| {
            eprintln!("exomotion: settings: {err}");
            Settings::default()
        })
    }

    /// Only one of this program at a time. With the icon beside the clock always, what was chosen stays for later. (The owner, 2026-12-31.)
    pub fn is_alone(&self) -> bool {
        self.one_window || self.tray
    }

    /// Where the icon is in `ICONS`; one that is not there any more is the usual one.
    pub fn icon_number(&self) -> usize {
        ICONS.iter().position(|icon| *icon == self.icon).unwrap_or(0)
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        let write = || -> Result<(), String> {
            let text = toml::to_string(self).map_err(|err| err.to_string())?;
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
            }
            // First beside it, so that a full disk does not leave half a file.
            let new = path.with_extension("toml.new");
            std::fs::write(&new, text)
                .and_then(|()| std::fs::rename(&new, &path))
                .map_err(|err| err.to_string())
        };
        if let Err(err) = write() {
            eprintln!("exomotion: {}: {err}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_of_the_user_belong_to_a_skin_and_a_look() {
        let mut settings = Settings { skin: "garuda".into(), ..Settings::default() };
        let color = |text: &str| Rgb::typed(text);
        settings.own_colors.entry("garuda".into()).or_default().dark.accent = color("#c58be6");
        settings.own_colors.entry(String::new()).or_default().light.window = color("#ffffff");
        let text = toml::to_string(&settings).unwrap();
        assert!(text.contains("[own-colors.garuda.dark]\naccent = \"#c58be6\""), "{text}");
        let again: Settings = toml::from_str(&text).unwrap();
        assert_eq!(again.own_colors, settings.own_colors);
        assert_eq!(again.own_colors[""].of(false).window, color("#ffffff"));
        assert!(again.own_colors["garuda"].of(false).is_empty() && again.icons_of.is_empty());
        // A slip of the pen: only this one colour is not there.
        let odd = "volume = 130.0\n[own-colors.garuda.dark]\naccent = \"red\"\nwindow = \"#000000\"\nroof = \"#111111\"\n";
        let odd: Settings = toml::from_str(odd).unwrap();
        let dark = odd.own_colors["garuda"].of(true);
        assert_eq!((odd.volume, dark.accent, dark.window), (130.0, None, color("#000000")));
    }

    #[test]
    fn with_the_icon_there_is_only_one() {
        let usual = Settings::default();
        assert!(usual.tray && !usual.tray_stays && usual.tray_look == "auto" && usual.is_alone());
        let several = Settings { one_window: false, ..usual };
        assert!(several.is_alone());
        assert!(!Settings { tray: false, ..several }.is_alone());
    }

    #[test]
    fn missing_and_unknown_entries_do_no_harm() {
        let settings: Settings = toml::from_str("volume = 130.0\nfrom_a_newer_version = 1\n").unwrap();
        assert_eq!(settings, Settings { volume: 130.0, ..Settings::default() });
        let text = toml::to_string(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
        assert!(text.contains("go_on = \"ask\"") && text.contains("[look]"), "{text}");
        let old = Settings { icon: "gone".into(), subtitles: 1.into(), ..settings };
        assert_eq!((old.icon_number(), old.subtitles), (0, Subtitles::Marked));
    }
}
