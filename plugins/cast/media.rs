//! What a device gets: the file as it is, or something that ffmpeg makes of it while it plays.
use crate::search::Way;
use crate::talk_cast::{Form, Play};
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

/// As much of a file as is needed here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub seconds: f64,
    pub video: String,
    /// "yuv420p"
    pub pixels: String,
    pub height: i64,
    pub hdr: bool,
    /// Coder and channels of the sound tracks.
    pub sounds: Vec<(String, i64)>,
    /// Coders of the subtitles.
    pub subtitles: Vec<String>,
}

/// A program without a window of its own.
pub fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub fn look(ffprobe: &str, path: &str) -> Facts {
    let told = command(ffprobe)
        .args(["-v", "error", "-show_format", "-show_streams", "-of", "json", "-i", path])
        .output();
    facts(&told.map(|told| String::from_utf8_lossy(&told.stdout).into_owned()).unwrap_or_default())
}

fn facts(told: &str) -> Facts {
    let told: Value = serde_json::from_str(told).unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let mut facts =
        Facts { seconds: text(&told["format"]["duration"]).parse().unwrap_or(0.0), ..Facts::default() };
    for stream in told["streams"].as_array().into_iter().flatten() {
        let coder = text(&stream["codec_name"]);
        match stream["codec_type"].as_str() {
            Some("video") if facts.video.is_empty() && stream["disposition"]["attached_pic"] != 1 => {
                facts.video = coder;
                facts.pixels = text(&stream["pix_fmt"]);
                facts.height = stream["height"].as_i64().unwrap_or(0);
                facts.hdr = ["smpte2084", "arib-std-b67"]
                    .contains(&stream["color_transfer"].as_str().unwrap_or_default());
            }
            Some("audio") => facts.sounds.push((coder, stream["channels"].as_i64().unwrap_or(2))),
            Some("subtitle") => facts.subtitles.push(coder),
            _ => {}
        }
    }
    facts
}

pub fn kind_of(path: &str) -> &'static str {
    match Path::new(path).extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "ts" | "m2ts" | "mts" => "video/mp2t",
        "avi" => "video/x-msvideo",
        "mpg" | "mpeg" | "vob" => "video/mpeg",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

pub fn is_text(coder: &str) -> bool {
    ["subrip", "srt", "text", "mov_text", "webvtt", "ass", "ssa"].contains(&coder)
}

/// These subtitles have to be in the picture: the device cannot show them.
fn into_picture(play: &Play, facts: &Facts, way: &Way) -> bool {
    let inside = play.subtitle.and_then(|number| facts.subtitles.get(number));
    let chromecast = matches!(way, Way::Chromecast { .. });
    play.subtitle_file.is_some() && !chromecast || inside.is_some_and(|coder| !chromecast || !is_text(coder))
}

/// The best form that the device should be able to play. `kinds`: what a television says about itself.
pub fn form(play: &Play, facts: &Facts, way: &Way, kinds: &[String]) -> Form {
    let kind = kind_of(&play.path);
    let sound = facts.sounds.get(play.audio).map_or("", |(coder, _)| coder.as_str());
    if into_picture(play, facts, way) {
        return Form::Converted;
    }
    let usual = facts.pixels.is_empty() || facts.pixels == "yuv420p" || facts.pixels == "yuvj420p";
    let (picture, whole) = match way {
        Way::Chromecast { hevc, .. } => {
            let picture = match facts.video.as_str() {
                "" => true,
                "h264" => usual,
                "hevc" => *hevc,
                _ => false,
            };
            let mp4 = kind == "video/mp4" && picture && ["", "aac", "mp3"].contains(&sound);
            let webm = kind == "video/webm" && ["vp8", "vp9"].contains(&facts.video.as_str()) && usual;
            let music = facts.video.is_empty() && kind.starts_with("audio/");
            (picture, mp4 || webm || music)
        }
        Way::Dlna(_) => {
            let picture = ["", "h264", "mpeg2video", "hevc"].contains(&facts.video.as_str())
                && (usual || facts.video == "hevc");
            // (Some call it "video/x-mkv", some televisions tell nothing at all.)
            let takes = |kind: &str| {
                kinds.iter().any(|one| one == kind || kind == "video/x-matroska" && one.contains("mkv"))
            };
            let heard = !["truehd", "flac", "opus", "vorbis"].contains(&sound) || facts.video.is_empty();
            (picture, picture && heard && (takes(kind) || kinds.is_empty() && kind == "video/mp4"))
        }
    };
    // Another track than the first one can only be chosen by us.
    if whole && play.audio == 0 {
        Form::AsItIs
    } else if picture {
        Form::Packed
    } else {
        Form::Converted
    }
}

/// HDR into usual colours.
const TO_SDR: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=0,zscale=t=bt709:m=bt709:r=tv,";

/// The kind of what `words` make.
pub fn made_kind(way: &Way, facts: &Facts) -> &'static str {
    match way {
        Way::Chromecast { .. } if facts.video.is_empty() => "audio/mp4",
        Way::Chromecast { .. } => "video/mp4",
        Way::Dlna(_) if facts.video.is_empty() => "audio/mpeg",
        Way::Dlna(_) => "video/mp2t",
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

/// For ffmpeg: what comes out goes to its standard output. `subtitles`: a text file with a harmless name in the folder where it runs.
pub fn make(
    play: &Play,
    facts: &Facts,
    way: &Way,
    form: Form,
    from: f64,
    subtitles: Option<&str>,
) -> Vec<String> {
    let mut all = words("-hide_banner -nostdin -loglevel error");
    all.extend(["-ss".into(), format!("{from:.3}"), "-i".into(), play.path.clone()]);
    let chromecast = matches!(way, Way::Chromecast { .. });
    if !facts.video.is_empty() {
        if form == Form::Converted {
            let colours = if facts.hdr { TO_SDR } else { "" };
            let smaller = if facts.height > 1080 { "scale=-2:1080:flags=bicubic," } else { "" };
            let picture = play
                .subtitle
                .filter(|number| facts.subtitles.get(*number).is_some_and(|coder| !is_text(coder)));
            let filter = match (picture, subtitles) {
                (Some(number), _) => format!(
                    "[0:v:0][0:s:{number}]overlay=eof_action=pass[p];[p]{colours}{smaller}format=yuv420p[v]"
                ),
                // The times in the file of the subtitles count from its beginning.
                (None, Some(name)) => {
                    format!("[0:v:0]{colours}{smaller}setpts=PTS+{from:.3}/TB,subtitles={name},setpts=PTS-{from:.3}/TB,format=yuv420p[v]")
                }
                _ => format!("[0:v:0]{colours}{smaller}format=yuv420p[v]"),
            };
            all.extend(["-filter_complex".into(), filter, "-map".into(), "[v]".into()]);
            all.extend(words(
                "-c:v libx264 -preset veryfast -crf 20 -maxrate 12M -bufsize 24M -profile:v high -level 4.1 -g 50 \
                 -color_primaries bt709 -color_trc bt709 -colorspace bt709",
            ));
        } else {
            all.extend(words("-map 0:v:0 -c:v copy"));
            if chromecast && facts.video == "hevc" {
                all.extend(words("-tag:v hvc1"));
            }
        }
    }
    if let Some((coder, _)) = facts.sounds.get(play.audio) {
        all.extend(words(&format!("-map 0:a:{}", play.audio)));
        let good: &[&str] = if chromecast { &["aac", "mp3"] } else { &["aac", "ac3", "eac3", "mp3", "mp2"] };
        all.extend(match facts.video.is_empty() {
            true if chromecast => words("-c:a aac -b:a 256k -ac 2"),
            true => words("-c:a libmp3lame -b:a 256k"),
            false if good.contains(&coder.as_str()) => words("-c:a copy"),
            false if chromecast => words("-c:a aac -b:a 192k -ac 2"),
            false => words("-c:a ac3 -b:a 448k -ar 48000"),
        });
    }
    all.extend(match (chromecast, facts.video.is_empty()) {
        (true, _) => words("-movflags frag_keyframe+empty_moov+default_base_moof -f mp4 pipe:1"),
        (false, true) => words("-f mp3 pipe:1"),
        (false, false) => words("-f mpegts pipe:1"),
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dlna::Services;

    fn cast(hevc: bool) -> Way {
        Way::Chromecast { place: "10.0.0.7:8009".parse().unwrap(), hevc }
    }

    fn television() -> Way {
        Way::Dlna(Services { transport: String::new(), sound: None, connection: None })
    }

    fn film(video: &str, sound: &str) -> Facts {
        let sounds = vec![(sound.into(), 6), ("aac".into(), 2)];
        Facts {
            seconds: 60.0,
            video: video.into(),
            pixels: "yuv420p".into(),
            height: 1080,
            sounds,
            ..Facts::default()
        }
    }

    fn play(path: &str) -> Play {
        Play { path: path.into(), ..Play::default() }
    }

    #[test]
    fn what_ffprobe_tells() {
        let told = r#"{"streams":[{"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}},
            {"codec_type":"video","codec_name":"hevc","pix_fmt":"yuv420p10le","height":2160,"color_transfer":"smpte2084","disposition":{"attached_pic":0}},
            {"codec_type":"audio","codec_name":"dts","channels":6},{"codec_type":"subtitle","codec_name":"subrip"}],"format":{"duration":"60.5"}}"#;
        let facts = facts(told);
        assert_eq!(
            (facts.video.as_str(), facts.height, facts.hdr, facts.seconds),
            ("hevc", 2160, true, 60.5)
        );
        assert_eq!((facts.sounds, facts.subtitles), (vec![("dts".into(), 6)], vec!["subrip".into()]));
    }

    #[test]
    fn a_chromecast() {
        let (old, new) = (cast(false), cast(true));
        assert_eq!(form(&play("a.mp4"), &film("h264", "aac"), &old, &[]), Form::AsItIs);
        assert_eq!(form(&play("a.mkv"), &film("h264", "aac"), &old, &[]), Form::Packed);
        assert_eq!(form(&play("a.mp4"), &film("h264", "dts"), &old, &[]), Form::Packed);
        assert_eq!(form(&Play { audio: 1, ..play("a.mp4") }, &film("h264", "aac"), &old, &[]), Form::Packed);
        assert_eq!(form(&play("a.mkv"), &film("hevc", "aac"), &old, &[]), Form::Converted);
        assert_eq!(form(&play("a.mkv"), &film("hevc", "aac"), &new, &[]), Form::Packed);
        assert_eq!(form(&play("a.webm"), &film("vp9", "opus"), &old, &[]), Form::AsItIs);
        let mut titled = film("h264", "aac");
        titled.subtitles = vec!["subrip".into(), "hdmv_pgs_subtitle".into()];
        assert_eq!(form(&Play { subtitle: Some(0), ..play("a.mp4") }, &titled, &old, &[]), Form::AsItIs);
        let pictures = Play { subtitle: Some(1), ..play("a.mp4") };
        assert_eq!(form(&pictures, &titled, &old, &[]), Form::Converted);
        assert!(make(&pictures, &titled, &old, Form::Converted, 5.0, None)
            .join(" ")
            .contains("[0:s:1]overlay"));
        let all = make(&play("a b.mkv"), &film("h264", "dts"), &old, Form::Packed, 5.0, None).join(" ");
        assert!(all.contains("-ss 5.000 -i a b.mkv -map 0:v:0 -c:v copy -map 0:a:0 -c:a aac"), "{all}");
        assert!(all.ends_with("-movflags frag_keyframe+empty_moov+default_base_moof -f mp4 pipe:1"), "{all}");
    }

    #[test]
    fn a_television() {
        let kinds = ["video/mp4".to_string(), "video/x-mkv".into()];
        assert_eq!(form(&play("a.mkv"), &film("hevc", "ac3"), &television(), &kinds), Form::AsItIs);
        assert_eq!(form(&play("a.avi"), &film("h264", "ac3"), &television(), &kinds), Form::Packed);
        assert_eq!(form(&play("a.mkv"), &film("av1", "aac"), &television(), &kinds), Form::Converted);
        assert_eq!(form(&play("a.mkv"), &film("h264", "truehd"), &television(), &kinds), Form::Packed);
        assert_eq!(
            form(
                &Play { subtitle_file: Some("a.srt".into()), ..play("a.mkv") },
                &film("h264", "ac3"),
                &television(),
                &kinds
            ),
            Form::Converted
        );
        let hdr = Facts { hdr: true, height: 2160, ..film("av1", "truehd") };
        let all = make(&play("a.mkv"), &hdr, &television(), Form::Converted, 90.0, Some("s.srt")).join(" ");
        assert!(
            all.contains("tonemap")
                && all.contains("scale=-2:1080")
                && all.contains("setpts=PTS+90.000/TB,subtitles=s.srt"),
            "{all}"
        );
        assert!(all.contains("-c:a ac3") && all.ends_with("-f mpegts pipe:1"), "{all}");
    }
}
