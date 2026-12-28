//! What is in a file: asks ffprobe.
use crate::run::command;
use crate::talk_cutter::About;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Other,
    Video,
    Audio,
    Subtitle,
    /// A font, for example.
    Attachment,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stream {
    pub index: usize,
    pub kind: Kind,
    pub codec: String,
    pub profile: String,
    pub channels: i32,
    /// Bits in a second; 0: not known.
    pub rate: u64,
    pub width: i32,
    pub height: i32,
    pub form: String,
    /// The colours, as ffmpeg calls them: transfer, primaries, matrix. Empty: not told.
    pub transfer: String,
    pub primaries: String,
    pub matrix: String,
    pub fps: f64,
    /// The lines come in two halves.
    pub interlaced: bool,
    pub dolby_vision: bool,
    /// Its kind and what lies below it (1: HDR10, 4: HLG): "8.1".
    pub dolby_kind: Option<(u8, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub seconds: f64,
    /// Many files do not begin at 0.
    pub start: f64,
    pub bytes: u64,
    pub streams: Vec<Stream>,
}

/// "24000/1001"
fn share(text: &str) -> f64 {
    let (above, below) = text.split_once('/').unwrap_or((text, "1"));
    match (above.parse::<f64>(), below.parse::<f64>()) {
        (Ok(above), Ok(below)) if below > 0.0 => above / below,
        _ => 0.0,
    }
}

/// ffprobe gives many numbers as texts.
fn number(value: &Value) -> f64 {
    value.as_f64().or_else(|| value.as_str()?.parse().ok()).unwrap_or(0.0)
}

fn stream(told: &Value, seconds: f64) -> Stream {
    let text =
        |name: &str| told[name].as_str().filter(|text| *text != "unknown").unwrap_or_default().to_string();
    let codec = text("codec_name");
    // A cover is a video for ffmpeg.
    let is_picture = number(&told["disposition"]["attached_pic"]) > 0.0
        || ["mjpeg", "png", "bmp", "gif", "tiff", "webp"].contains(&codec.as_str());
    let kind = match told["codec_type"].as_str() {
        Some("video") if !is_picture => Kind::Video,
        Some("audio") => Kind::Audio,
        Some("subtitle") => Kind::Subtitle,
        Some("attachment") => Kind::Attachment,
        _ => Kind::Other,
    };
    // Matroska knows the rate only from its statistics.
    let tag = |name: &str| {
        let tags = told["tags"].as_object()?;
        tags.iter()
            .find(|(key, _)| *key == name || key.starts_with(&format!("{name}-")))
            .map(|(_, value)| number(value))
    };
    let mut rate = number(&told["bit_rate"]);
    if rate <= 0.0 {
        rate = tag("BPS").unwrap_or(0.0);
    }
    if rate <= 0.0 && seconds > 0.0 {
        rate = tag("NUMBER_OF_BYTES").unwrap_or(0.0) * 8.0 / seconds;
    }
    let dolby = told["side_data_list"].as_array().into_iter().flatten().find(|data| {
        data["side_data_type"]
            .as_str()
            .is_some_and(|name| name.contains("DOVI") || name.contains("Dolby Vision"))
    });
    let dolby_kind = dolby.and_then(|data| {
        let of = |name: &str| u8::try_from(data[name].as_u64()?).ok();
        Some((of("dv_profile")?, of("dv_bl_signal_compatibility_id")?))
    });
    let fps = [share(&text("avg_frame_rate")), share(&text("r_frame_rate"))];
    Stream {
        index: number(&told["index"]) as usize,
        kind,
        codec,
        profile: text("profile"),
        channels: number(&told["channels"]) as i32,
        rate: rate as u64,
        width: number(&told["width"]) as i32,
        height: number(&told["height"]) as i32,
        form: text("pix_fmt"),
        transfer: text("color_transfer"),
        primaries: text("color_primaries"),
        matrix: text("color_space"),
        fps: fps.into_iter().find(|fps| *fps > 0.0).unwrap_or(25.0),
        interlaced: ["tt", "bb", "tb", "bt"].contains(&text("field_order").as_str()),
        dolby_vision: dolby.is_some(),
        dolby_kind,
    }
}

pub fn read(told: &str) -> Option<File> {
    let told: Value = serde_json::from_str(told).ok()?;
    let format = &told["format"];
    let seconds = number(&format["duration"]);
    let streams = told["streams"].as_array()?.iter().map(|one| stream(one, seconds)).collect();
    Some(File {
        seconds,
        start: number(&format["start_time"]),
        bytes: number(&format["size"]) as u64,
        streams,
    })
}

pub fn look(ffprobe: &Path, file: &Path) -> Result<File, String> {
    let done = command(ffprobe)
        .args(["-v", "error", "-show_format", "-show_streams", "-of", "json", "-i"])
        .arg(file)
        .output()
        .map_err(|err| format!("ffprobe: {err}"))?;
    let why = || String::from_utf8_lossy(&done.stderr).trim().lines().last().unwrap_or("ffprobe").to_string();
    read(&String::from_utf8_lossy(&done.stdout)).filter(|file| !file.streams.is_empty()).ok_or_else(why)
}

/// What the first picture tells about its brightness ("Mastering display metadata", "Content light level metadata").
pub fn light(ffprobe: &Path, file: &Path) -> Vec<String> {
    let mut all = beside(ffprobe, file);
    all.retain(|name| name.contains("Mastering display") || name.contains("light level"));
    all
}

/// The names of everything that lies beside the first picture.
pub fn beside(ffprobe: &Path, file: &Path) -> Vec<String> {
    let done = command(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "V:0",
            "-read_intervals",
            "%+#1",
            "-show_frames",
            "-of",
            "json",
            "-i",
        ])
        .arg(file)
        .output();
    let told = done.map(|done| String::from_utf8_lossy(&done.stdout).into_owned()).unwrap_or_default();
    beside_in(&told)
}

fn beside_in(told: &str) -> Vec<String> {
    let told: Value = serde_json::from_str(told).unwrap_or_default();
    let side = told["frames"][0]["side_data_list"].as_array().cloned().unwrap_or_default();
    let names = side.iter().filter_map(|data| data["side_data_type"].as_str());
    names.map(String::from).collect()
}

impl Stream {
    pub fn is_hdr(&self) -> bool {
        ["smpte2084", "arib-std-b67"].contains(&self.transfer.as_str())
    }

    /// x265 and AV1 can write its Dolby Vision again. (Kind 5 has nothing usual below it, kind 7 has a second picture.)
    pub fn keeps_dolby(&self) -> bool {
        matches!(self.dolby_kind, Some((8 | 10, 1 | 4)))
    }

    /// Dolby Atmos or DTS:X.
    pub fn is_spatial(&self) -> bool {
        self.profile.contains("Atmos") || self.profile.contains("DTS:X")
    }

    pub fn is_lossless(&self) -> bool {
        ["truehd", "mlp", "flac", "alac", "wavpack", "tta", "ape"].contains(&self.codec.as_str())
            || self.codec.starts_with("pcm_")
            || (self.codec == "dts" && self.profile.contains("MA"))
    }

    /// Subtitles as text, not as pictures.
    pub fn is_text(&self) -> bool {
        ["subrip", "srt", "text", "mov_text", "webvtt", "ass", "ssa"].contains(&self.codec.as_str())
    }

    pub fn ten_bit(&self) -> bool {
        self.form.contains("10") || self.form.contains("12")
    }
}

impl File {
    pub fn all(&self, kind: Kind) -> impl Iterator<Item = &Stream> {
        self.streams.iter().filter(move |stream| stream.kind == kind)
    }

    pub fn video(&self) -> Option<&Stream> {
        self.all(Kind::Video).next()
    }

    pub fn about(&self) -> About {
        let video = self.video().cloned().unwrap_or_default();
        let hdr = match video.transfer.as_str() {
            _ if video.dolby_vision => match video.dolby_kind {
                Some((kind, base)) => format!("Dolby Vision {kind}.{base}"),
                None => "Dolby Vision".into(),
            },
            "smpte2084" => "HDR10".into(),
            "arib-std-b67" => "HLG".into(),
            _ => String::new(),
        };
        About {
            seconds: self.seconds,
            bytes: self.bytes,
            width: video.width,
            height: video.height,
            video: video.codec,
            hdr,
            spatial: self.all(Kind::Audio).any(Stream::is_spatial),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film() {
        let told = r#"{"streams":[
          {"index":0,"codec_name":"mjpeg","codec_type":"video","disposition":{"attached_pic":1}},
          {"index":1,"codec_name":"hevc","codec_type":"video","width":3840,"height":2160,"pix_fmt":"yuv420p10le","color_transfer":"smpte2084",
           "color_primaries":"bt2020","color_space":"bt2020nc","avg_frame_rate":"24000/1001","field_order":"progressive","disposition":{"attached_pic":0},
           "side_data_list":[{"side_data_type":"DOVI configuration record","dv_profile":8}]},
          {"index":2,"codec_name":"truehd","codec_type":"audio","profile":"Dolby TrueHD + Dolby Atmos","channels":8,"tags":{"BPS-eng":"4500000"}},
          {"index":3,"codec_name":"hdmv_pgs_subtitle","codec_type":"subtitle"},
          {"index":4,"codec_name":"ttf","codec_type":"attachment"}],
          "format":{"duration":"7200.5","start_time":"0.021","size":"60000000000"}}"#;
        let file = read(told).unwrap();
        let video = file.video().unwrap();
        assert_eq!((video.index, video.width, video.ten_bit(), video.is_hdr()), (1, 3840, true, true));
        assert!((video.fps - 23.976).abs() < 0.001 && !video.interlaced && video.dolby_vision);
        let sound = file.all(Kind::Audio).next().unwrap();
        assert!(sound.is_lossless() && sound.is_spatial() && sound.rate == 4_500_000 && sound.channels == 8);
        assert!(!file.all(Kind::Subtitle).next().unwrap().is_text());
        assert_eq!((file.about().hdr.as_str(), file.start), ("Dolby Vision", 0.021));
        assert!(read("no json").is_none());
        let frame = r#"{"frames":[{"side_data_list":[{"side_data_type":"Mastering display metadata"},{"side_data_type":"x"}]}]}"#;
        assert_eq!(beside_in(frame), ["Mastering display metadata", "x"]);
    }
}
