//! What is written in a file (title, artist ...) and what its streams are, line by line, out of what mpv tells.
use crate::info::{bits, bytes, short};
use crate::player::{clock, State};
use crate::tracks::{channel_name, codec, language};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// The word of a name (`MediaWords` in ui/media.slint), and the value; without one: the name of a part, perhaps with a number behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub word: String,
    pub number: Option<i64>,
    pub value: String,
}

/// These first, in this order; the others in that of the alphabet.
const KNOWN: [&str; 14] = [
    "title",
    "artist",
    "album",
    "album_artist",
    "track",
    "genre",
    "date",
    "composer",
    "director",
    "language",
    "description",
    "comment",
    "copyright",
    "encoder",
];

/// Everything that mpv tells of a stream and that is shown.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Stream {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    codec_desc: Option<String>,
    codec_profile: Option<String>,
    decoder: Option<String>,
    decoder_desc: Option<String>,
    demux_w: Option<i64>,
    demux_h: Option<i64>,
    demux_fps: Option<f64>,
    demux_bitrate: Option<f64>,
    demux_rotation: Option<i64>,
    demux_channel_count: Option<i64>,
    demux_samplerate: Option<f64>,
    default: bool,
    forced: bool,
    albumart: bool,
    external_filename: Option<String>,
    selected: bool,
}

fn line(word: &str, value: impl Into<String>) -> Line {
    Line { word: word.into(), number: None, value: value.into().trim().replace(['\r', '\0'], "") }
}

fn part(word: &str, number: Option<i64>) -> Line {
    Line { word: word.into(), number, value: String::new() }
}

/// The tab "General": the file, and what is written in it.
pub fn general(state: &State) -> Vec<Line> {
    let Some(file) = state.file.as_deref() else { return Vec::new() };
    let number = |name: &str| state.detail(name).parse::<f64>().ok().filter(|number| *number > 0.0);
    let mut all = vec![part("file", None)];
    if file.contains("://") {
        all.push(line("file", file));
    } else {
        let path = Path::new(file);
        all.push(line("file", path.file_name().unwrap_or_default().to_string_lossy()));
        all.push(line("folder", path.parent().unwrap_or(path).to_string_lossy()));
    }
    all.push(line("size", number("file-size").map(bytes).unwrap_or_default()));
    all.push(line("duration", if state.duration > 0.0 { clock(state.duration) } else { String::new() }));
    all.push(line("format", state.detail("file-format").replace(',', "/")));
    all.push(line(
        "chapters",
        if state.chapters.is_empty() { String::new() } else { state.chapters.len().to_string() },
    ));
    all.push(part("written", None));
    // (The names come in any case: "TITLE", "Title".)
    let written: BTreeMap<String, String> =
        serde_json::from_str(state.detail("metadata")).unwrap_or_default();
    let mut written: Vec<(String, String)> = written
        .into_iter()
        .map(|(name, value)| (name.to_lowercase(), value))
        .filter(|(_, value)| !value.trim().is_empty())
        .collect();
    let place = |name: &str| KNOWN.iter().position(|known| *known == name).unwrap_or(KNOWN.len());
    written.sort_by(|a, b| (place(&a.0), &a.0).cmp(&(place(&b.0), &b.0)));
    if written.is_empty() {
        all.push(part("nothing", None));
    }
    all.extend(written.iter().map(|(name, value)| line(name, value)));
    without_empty(all)
}

/// The tab "Codecs": every stream.
pub fn codecs(state: &State) -> Vec<Line> {
    let streams: Vec<Stream> = serde_json::from_str(&state.streams).unwrap_or_default();
    let mut all = Vec::new();
    for one in &streams {
        let film = one.kind == "video" && !one.albumart;
        all.push(part(if one.albumart { "cover" } else { &one.kind }, Some(one.id)));
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        let name = one.codec.as_deref().map(codec).unwrap_or_default();
        let more = text(&one.codec_desc);
        // (The long name has the short one in it nearly always: "AAC (Advanced Audio Coding)", "H.264 / AVC".)
        let plain =
            |text: &str| text.to_lowercase().replace(|letter: char| !letter.is_ascii_alphanumeric(), "");
        let both = if more.is_empty() {
            name
        } else if plain(&more).contains(&plain(&name)) {
            more
        } else {
            format!("{name} ({more})")
        };
        all.push(line("codec", both));
        all.push(line("profile", text(&one.codec_profile)));
        all.push(line("title", text(&one.title)));
        all.push(line(
            "language",
            one.lang.as_deref().filter(|lang| !lang.is_empty()).map(language).unwrap_or_default(),
        ));
        if let (Some(width), Some(height)) = (one.demux_w, one.demux_h) {
            all.push(line("picture", format!("{width} × {height}")));
        }
        if film {
            all.push(line("fps", one.demux_fps.filter(|fps| *fps > 0.0).map(short).unwrap_or_default()));
            all.push(line(
                "turned",
                one.demux_rotation.filter(|by| *by != 0).map(|by| format!("{by}°")).unwrap_or_default(),
            ));
        }
        if one.kind == "audio" {
            all.push(line("channels", one.demux_channel_count.map(channel_name).unwrap_or_default()));
            let rate = one.demux_samplerate.filter(|rate| *rate > 0.0);
            all.push(line(
                "sampling",
                rate.map(|rate| format!("{} kHz", short(rate / 1000.0))).unwrap_or_default(),
            ));
        }
        // What the file does not tell is measured while it plays.
        let measured = match one.kind.as_str() {
            "video" if one.selected && film => state.detail("video-bitrate").parse().ok(),
            "audio" if one.selected => state.detail("audio-bitrate").parse().ok(),
            _ => None,
        };
        all.push(line(
            "rate",
            one.demux_bitrate.or(measured).filter(|rate| *rate > 0.0).map(bits).unwrap_or_default(),
        ));
        if film && one.selected {
            all.push(line("pixels", state.detail("video-params/pixelformat")));
            let gamma = match state.detail("video-params/gamma") {
                "pq" => "HDR (PQ)",
                "hlg" => "HDR (HLG)",
                other => other,
            };
            let colours = [state.detail("video-params/primaries"), gamma];
            all.push(line(
                "colours",
                colours.into_iter().filter(|one| !one.is_empty()).collect::<Vec<_>>().join(", "),
            ));
            let card = Some(state.detail("hwdec-current")).filter(|card| !matches!(*card, "" | "no"));
            all.push(line("decoder", card.map_or_else(|| text(&one.decoder), String::from)));
        } else if one.selected {
            all.push(line(
                "decoder",
                if one.decoder_desc.is_some() { text(&one.decoder_desc) } else { text(&one.decoder) },
            ));
        }
        all.push(line("external", text(&one.external_filename)));
        // (Words of ours again: the window translates them.)
        let marks = [(one.selected, "played"), (one.default, "default"), (one.forced, "forced")];
        all.push(line(
            "marked",
            marks.iter().filter(|(is, _)| *is).map(|(_, word)| *word).collect::<Vec<_>>().join(","),
        ));
    }
    without_empty(all)
}

/// A part stays; a line without a value goes.
fn without_empty(all: Vec<Line>) -> Vec<Line> {
    let parts = ["file", "written", "nothing", "video", "audio", "sub", "cover"];
    all.into_iter().filter(|line| !line.value.is_empty() || parts.contains(&line.word.as_str())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film() -> State {
        let mut state = State { file: Some("/films/a.mkv".into()), duration: 5420.0, ..State::default() };
        let metadata = r#"{"ENCODER":"libebml","Title":"Autumn","ZEBRA":"x","GENRE":" "}"#;
        state.details.insert("metadata".into(), metadata.into());
        state.details.insert("hwdec-current".into(), "nvdec".into());
        state.streams = r#"[{"id":1,"type":"video","codec":"hevc","codec-desc":"H.265 / HEVC","codec-profile":"Main 10","demux-w":3840,"demux-h":2160,"demux-fps":23.976024,"selected":true,"default":true},
            {"id":1,"type":"audio","lang":"hun","codec":"ac3","demux-channel-count":6,"demux-samplerate":48000,"demux-bitrate":448000,"title":"Szinkron"},
            {"id":2,"type":"sub","codec":"subrip","forced":true,"something-new":[1]}]"#.into();
        state
    }

    fn told(lines: &[Line], word: &str) -> Vec<String> {
        lines
            .iter()
            .filter(|line| line.word == word && !line.value.is_empty())
            .map(|line| line.value.clone())
            .collect()
    }

    #[test]
    fn what_is_written_in_the_file() {
        let lines = general(&film());
        assert_eq!(
            (told(&lines, "title"), told(&lines, "folder")),
            (vec!["Autumn".into()], vec!["/films".into()])
        );
        assert_eq!((told(&lines, "duration"), told(&lines, "genre").len()), (vec!["1:30:20".into()], 0));
        let words: Vec<&str> = lines.iter().map(|line| line.word.as_str()).collect();
        assert_eq!(words[words.len() - 3..], ["title", "encoder", "zebra"]);
        let nothing = general(&State { file: Some("/b.avi".into()), ..State::default() });
        assert_eq!(nothing.last().unwrap().word, "nothing");
        assert!(general(&State::default()).is_empty());
    }

    #[test]
    fn every_stream() {
        let lines = codecs(&film());
        let parts: Vec<_> = lines
            .iter()
            .filter(|line| line.value.is_empty())
            .map(|line| (line.word.as_str(), line.number))
            .collect();
        assert_eq!(parts, [("video", Some(1)), ("audio", Some(1)), ("sub", Some(2))]);
        assert_eq!(told(&lines, "picture"), ["3840 × 2160"]);
        assert_eq!(told(&lines, "codec"), ["H.265 / HEVC", "Dolby Digital", "SUBRIP"]);
        assert_eq!(
            (told(&lines, "fps"), told(&lines, "rate")),
            (vec!["23.976".into()], vec!["448 kbit/s".into()])
        );
        assert_eq!(
            (told(&lines, "language"), told(&lines, "decoder")),
            (vec!["Magyar".into()], vec!["nvdec".into()])
        );
        assert_eq!(told(&lines, "marked"), ["played,default", "forced"]);
        assert!(codecs(&State::default()).is_empty());
    }
}
