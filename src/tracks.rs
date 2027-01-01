//! Sound and subtitle tracks, sound devices and chapters, as mpv lists them (JSON), and their names for the menus.
use crate::settings::Subtitles;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Some files have several pictures: another angle, another cut.
    Video,
    Audio,
    Subtitle,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Track {
    pub id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    demux_channel_count: Option<i64>,
    demux_w: Option<i64>,
    demux_h: Option<i64>,
    /// The picture on the cover of music, not a film.
    albumart: bool,
    /// From a file of its own.
    pub external: bool,
    external_filename: Option<String>,
    /// The file says that this one is meant to be seen.
    default: bool,
    forced: bool,
    pub selected: bool,
    /// Of two that are chosen: 1 is the second one (subtitles).
    main_selection: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Output {
    /// For mpv.
    pub name: String,
    /// For people.
    pub description: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Chapter {
    title: Option<String>,
    pub time: f64,
}

/// The sound systems whose devices are offered first: the first one that has any. (mpv lists those of all of them, so each device comes several times.)
const SYSTEMS: [&str; 5] = ["wasapi", "coreaudio", "pipewire", "pulse", "alsa"];

impl Output {
    fn system(&self) -> &str {
        self.name.split('/').next().unwrap_or_default()
    }

    /// "HDA Intel PCH, ALC3204 Analog/5.1 Surround output to Front, Center ..." is "ALC3204 Analog, 5.1".
    fn short(&self) -> String {
        if self.system() != "alsa" {
            return self.description.clone();
        }
        let Some((device, how)) = self.description.split_once('/') else { return self.description.clone() };
        let device = device.split_once(", ").map_or(device, |(_, device)| device);
        let how = match how.split_once(" Surround output") {
            Some((number, _)) => number,
            None if how.starts_with("Front output") => "stereo",
            None if how == "Default Audio Device" || device.contains("HDMI") && how.contains("HDMI") => "",
            None => how,
        };
        if how.is_empty() {
            device.into()
        } else {
            format!("{device}, {how}")
        }
    }
}

/// An output for the menu: its name for mpv, and the one for people.
pub type Offered = (String, String);

/// What the menu offers: first the devices of the sound system that is used, and the one that is chosen, each once; then all others, with their system behind them.
/// ("auto" is always there, and has its name from the window.)
pub fn offered(all: &[Output], chosen: &str) -> (Vec<Offered>, Vec<Offered>) {
    let real = |output: &&Output| output.name.contains('/');
    let system =
        SYSTEMS.iter().find(|system| all.iter().filter(real).any(|output| output.system() == **system));
    let (mut first, mut more) = (Vec::new(), Vec::new());
    for output in all.iter().filter(|output| output.name != "auto") {
        let of_system = real(&output) && system.is_some_and(|system| output.system() == *system);
        // (ALSA has each device in ten forms: only without another system they come first.)
        if of_system {
            first.push((output.name.clone(), output.short()));
        } else {
            let name = if real(&output) {
                format!("{} ({})", output.short(), output.system())
            } else {
                output.description.clone()
            };
            let list = if output.name == chosen { &mut first } else { &mut more };
            list.push((output.name.clone(), name));
        }
    }
    (first, more)
}

/// A list of mpv; what cannot be read is an empty one.
pub fn list<T: for<'a> Deserialize<'a>>(json: Option<&str>) -> Vec<T> {
    json.and_then(|json| serde_json::from_str(json).ok()).unwrap_or_default()
}

impl Track {
    pub fn is(&self, kind: Kind) -> bool {
        match kind {
            Kind::Video => self.is_film(),
            Kind::Audio => self.kind == "audio",
            Kind::Subtitle => self.kind == "sub",
        }
    }

    /// Subtitles with a look of their own.
    pub fn has_own_look(&self) -> bool {
        matches!(self.codec.as_deref(), Some("ass" | "ssa"))
    }

    /// The one that is seen or heard, not the second one.
    pub fn is_main(&self) -> bool {
        self.selected && self.main_selection != Some(1)
    }

    pub fn is_second(&self) -> bool {
        self.selected && self.main_selection == Some(1)
    }

    /// The file of its own that it comes from.
    pub fn file(&self) -> Option<&str> {
        self.external_filename.as_deref().filter(|_| self.external)
    }

    pub fn is_film(&self) -> bool {
        self.kind == "video" && !self.albumart
    }

    pub fn is_cover(&self) -> bool {
        self.kind == "video" && self.albumart
    }

    /// An amplifier unpacks this itself (`player::spdif`).
    pub fn is_for_amplifier(&self) -> bool {
        matches!(self.codec.as_deref(), Some("ac3" | "dts" | "dca"))
    }

    /// "Magyar, AC-3 5.1 (Szinkron)"; without anything to tell: "2".
    pub fn name(&self) -> String {
        let mut name = self.lang.as_deref().filter(|lang| !lang.is_empty()).map(language).unwrap_or_default();
        let mut sound = self.codec.as_deref().map(codec).unwrap_or_default();
        if let Some(channels) = self.demux_channel_count.filter(|_| self.kind == "audio") {
            sound = format!("{sound} {}", channel_name(channels));
        }
        let title = self.title.as_deref().unwrap_or_default().trim();
        if let (true, Some(wide), Some(high)) = (self.is_film(), self.demux_w, self.demux_h) {
            sound = format!("{sound} {wide} × {high}");
        }
        if (self.kind == "audio" || self.is_film()) && !sound.trim().is_empty() {
            name = if name.is_empty() { sound } else { format!("{name}, {sound}") };
        }
        if !title.is_empty() && title != name {
            name = if name.is_empty() { title.into() } else { format!("{name} ({title})") };
        }
        if name.is_empty() {
            self.id.to_string()
        } else {
            name
        }
    }
}

impl Chapter {
    pub fn name(&self, number: usize) -> String {
        let title = self.title.as_deref().unwrap_or_default().trim();
        let time = crate::player::clock(self.time);
        if title.is_empty() {
            format!("{}.  {time}", number + 1)
        } else {
            format!("{}. {title}  {time}", number + 1)
        }
    }
}

/// The subtitles that begin by themselves: a file of its own beside the video, first one in the language of the window.
pub fn first_subtitle(tracks: &[Track], own_language: &str, rule: Subtitles) -> Option<i64> {
    if rule == Subtitles::Never {
        return None;
    }
    let subtitles = || tracks.iter().filter(|track| track.is(Kind::Subtitle));
    let beside = || subtitles().filter(|track| track.external);
    let fits = |track: &&Track| track.lang.as_deref().is_some_and(|lang| short(lang) == own_language);
    let marked = || subtitles().find(|track| rule == Subtitles::Marked && (track.default || track.forced));
    beside().find(fits).or_else(|| beside().next()).or_else(marked).map(|track| track.id)
}

/// The two letters of a language: "hun", "hu-HU" and "hu" are the same.
fn short(code: &str) -> &str {
    let code = code.split(['-', '_']).next().unwrap_or(code);
    LANGUAGES.iter().find(|(_, codes)| codes.contains(&code)).map_or(code, |(_, codes)| codes[0])
}

/// The language by its own name, as everybody looks for his own.
pub fn language(code: &str) -> String {
    let known = short(code);
    LANGUAGES
        .iter()
        .find(|(_, codes)| codes[0] == known)
        .map_or_else(|| code.into(), |(name, _)| (*name).into())
}

const LANGUAGES: [(&str, &[&str]); 34] = [
    ("Magyar", &["hu", "hun"]),
    ("Deutsch", &["de", "ger", "deu"]),
    ("English", &["en", "eng"]),
    ("Français", &["fr", "fre", "fra"]),
    ("Español", &["es", "spa"]),
    ("Italiano", &["it", "ita"]),
    ("Português", &["pt", "por"]),
    ("Nederlands", &["nl", "dut", "nld"]),
    ("Polski", &["pl", "pol"]),
    ("Čeština", &["cs", "cze", "ces"]),
    ("Slovenčina", &["sk", "slo", "slk"]),
    ("Slovenščina", &["sl", "slv"]),
    ("Hrvatski", &["hr", "hrv"]),
    ("Srpski", &["sr", "srp"]),
    ("Română", &["ro", "rum", "ron"]),
    ("Български", &["bg", "bul"]),
    ("Русский", &["ru", "rus"]),
    ("Українська", &["uk", "ukr"]),
    ("Ελληνικά", &["el", "gre", "ell"]),
    ("Türkçe", &["tr", "tur"]),
    ("Svenska", &["sv", "swe"]),
    ("Norsk", &["no", "nor", "nb", "nob"]),
    ("Dansk", &["da", "dan"]),
    ("Suomi", &["fi", "fin"]),
    ("Eesti", &["et", "est"]),
    ("Latviešu", &["lv", "lav"]),
    ("Lietuvių", &["lt", "lit"]),
    ("العربية", &["ar", "ara"]),
    ("עברית", &["he", "heb"]),
    ("हिन्दी", &["hi", "hin"]),
    ("日本語", &["ja", "jpn"]),
    ("한국어", &["ko", "kor"]),
    ("中文", &["zh", "chi", "zho"]),
    ("Tiếng Việt", &["vi", "vie"]),
];

/// The codec by the name on the box.
pub fn codec(name: &str) -> String {
    match name {
        "ac3" => "Dolby Digital".into(),
        "eac3" => "Dolby Digital+".into(),
        "truehd" => "Dolby TrueHD".into(),
        "dts" | "dca" => "DTS".into(),
        "aac" => "AAC".into(),
        "mp3" | "mp3float" => "MP3".into(),
        "flac" => "FLAC".into(),
        "opus" => "Opus".into(),
        "vorbis" => "Vorbis".into(),
        other if other.starts_with("pcm") => "PCM".into(),
        "h264" => "H.264".into(),
        "hevc" => "H.265".into(),
        "mpeg2video" => "MPEG-2".into(),
        other => other.to_uppercase(),
    }
}

pub fn channel_name(channels: i64) -> String {
    match channels {
        1 => "mono".into(),
        2 => "stereo".into(),
        6 => "5.1".into(),
        7 => "6.1".into(),
        8 => "7.1".into(),
        other => format!("{other} ch"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_output_once() {
        let output =
            |(name, description): (&str, &str)| Output { name: name.into(), description: description.into() };
        let all: Vec<Output> = [
            ("auto", "Autoselect device"),
            ("pipewire", "Default (pipewire)"),
            ("pipewire/alsa_output.pci.analog-stereo", "Built-in Audio Analog Stereo"),
            ("pulse/alsa_output.pci.analog-stereo", "Built-in Audio Analog Stereo"),
            ("alsa", "Default (alsa)"),
            ("alsa/pipewire", "PipeWire Sound Server"),
            ("alsa/sysdefault:CARD=PCH", "HDA Intel PCH, ALC3204 Analog/Default Audio Device"),
            ("alsa/surround51:CARD=PCH", "HDA Intel PCH, ALC3204 Analog/5.1 Surround output to Front, Center, Rear and Subwoofer speakers"),
            ("alsa/hdmi:CARD=PCH,DEV=1", "HDA Intel PCH, HDMI 1/HDMI Audio Output"),
            ("jack", "Default (jack)"),
        ]
        .map(output)
        .into();
        let names = |list: &[Offered]| list.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>();
        let (first, more) = offered(&all, "auto");
        assert_eq!(names(&first), ["Built-in Audio Analog Stereo"]);
        assert_eq!(more.len() + first.len() + 1, all.len(), "nothing is lost");
        assert!(
            names(&more).contains(&"ALC3204 Analog, 5.1 (alsa)".into())
                && names(&more).contains(&"HDMI 1 (alsa)".into()),
            "{more:?}"
        );
        // What was chosen there is in the short list, too.
        let (first, _) = offered(&all, "alsa/hdmi:CARD=PCH,DEV=1");
        assert_eq!(names(&first), ["Built-in Audio Analog Stereo", "HDMI 1 (alsa)"]);
        // Only ALSA: then its devices come first. And Windows has one system only.
        let (first, more) = offered(&all[4..9], "auto");
        assert_eq!((names(&first)[1].as_str(), more.len()), ("ALC3204 Analog", 1));
        let windows =
            [("auto", "Autoselect device"), ("wasapi/{1}", "Speakers"), ("openal", "Default (openal)")]
                .map(output);
        assert_eq!(
            (names(&offered(&windows, "auto").0), offered(&windows, "auto").1.len()),
            (vec!["Speakers".into()], 1)
        );
    }

    const TRACKS: &str = r#"[
        {"id":1,"type":"video","codec":"h264","selected":true,"external":false},
        {"id":1,"type":"audio","lang":"eng","codec":"aac","demux-channel-count":6,"selected":false,"new-thing":[1]},
        {"id":2,"type":"audio","lang":"hun","title":"Szinkron","codec":"ac3","demux-channel-count":6,"selected":true},
        {"id":3,"type":"audio","codec":"dts","demux-channel-count":2},
        {"id":1,"type":"sub","lang":"hun","codec":"subrip","external":false,"default":true},
        {"id":2,"type":"sub","title":"film.srt","codec":"subrip","external":true},
        {"id":3,"type":"sub","lang":"hu","codec":"subrip","external":true},
        {"id":4,"type":"sub"}
    ]"#;

    #[test]
    fn names_of_tracks() {
        let tracks: Vec<Track> = list(Some(TRACKS));
        let names = |kind| tracks.iter().filter(|track| track.is(kind)).map(Track::name).collect::<Vec<_>>();
        let audio = ["English, AAC 5.1", "Magyar, Dolby Digital 5.1 (Szinkron)", "DTS stereo"];
        assert_eq!(names(Kind::Audio), audio);
        assert_eq!(names(Kind::Subtitle), ["Magyar", "film.srt", "Magyar", "4"]);
        assert!(tracks[2].selected && !tracks[1].selected);
        assert!(tracks[0].is_film() && !tracks[0].is_cover() && !tracks[1].is_film());
    }

    #[test]
    fn only_subtitles_of_their_own_begin_by_themselves() {
        let tracks: Vec<Track> = list(Some(TRACKS));
        let first = |count: usize, language, rule| first_subtitle(&tracks[..count], language, rule);
        assert_eq!(first(8, "hu", Subtitles::Beside), Some(3));
        assert_eq!(first(8, "de", Subtitles::Beside), Some(2));
        // The one inside the film does not, even in the right language.
        assert_eq!(first(5, "hu", Subtitles::Beside), None);
        assert_eq!(first(5, "de", Subtitles::Marked), Some(1));
        assert_eq!(first(8, "de", Subtitles::Marked), Some(2));
        assert_eq!(first(8, "hu", Subtitles::Never), None);
    }

    #[test]
    fn broken_lists_are_empty() {
        assert!(list::<Track>(Some("{")).is_empty() && list::<Track>(None).is_empty());
    }

    #[test]
    fn chapters_without_a_title_have_their_number() {
        let chapters: Vec<Chapter> = list(Some(r#"[{"title":"Eleje","time":0.0},{"time":80.0}]"#));
        assert_eq!([chapters[0].name(0), chapters[1].name(1)], ["1. Eleje  0:00", "2.  1:20"]);
    }
}
