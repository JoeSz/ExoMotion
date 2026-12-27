//! Which sound track is packed again, and how: the table of the owner's script convert_videos.sh.
use crate::probe::Stream;
use crate::talk_cutter::{Audio, Form};

#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    Copy,
    Pack { coder: &'static str, rate: u32, channels: i32 },
}

/// So much larger than wanted a track may be and is still copied, in percent.
const MORE: u64 = 10;

/// Whether this form takes the track as it is.
fn takes(form: Form, codec: &str) -> bool {
    match form {
        Form::Mp4 => ["aac", "ac3", "eac3", "mp3", "alac", "flac", "opus", "dts"].contains(&codec),
        Form::Webm => ["opus", "vorbis"].contains(&codec),
        _ => true,
    }
}

fn wanted(form: Form, channels: i32) -> Track {
    let pack = |coder, rate| Track::Pack { coder, rate, channels: 0 };
    match (form, channels) {
        (Form::Webm, ..=2) => pack("libopus", 128),
        (Form::Webm, 3..=6) => pack("libopus", 256),
        (Form::Webm, _) => pack("libopus", 384),
        // One channel goes out as two: that plays everywhere.
        (_, ..=1) => Track::Pack { coder: "ac3", rate: 192, channels: 2 },
        (_, 2) => pack("ac3", 192),
        (_, 3..=6) => pack("eac3", 256),
        // The coder of ffmpeg for E-AC-3 ends at 5.1.
        _ => pack("aac", 384),
    }
}

pub fn plan(track: &Stream, wish: Audio, form: Form) -> Track {
    let fits = takes(form, &track.codec);
    // No coder for that many.
    if track.channels > 8 && fits {
        return Track::Copy;
    }
    let target = wanted(form, track.channels);
    let Track::Pack { rate, channels, .. } = &target else { return target };
    let limit = u64::from(*rate) * 1000 * (100 + MORE) / 100;
    let small = track.rate > 0 && track.rate <= limit && !track.is_lossless() && *channels == 0;
    match wish {
        _ if !fits => target,
        Audio::Copy => Track::Copy,
        Audio::Smart if small => Track::Copy,
        _ => target,
    }
}

/// `number`: which sound track of the new file it is.
pub fn words(number: usize, track: &Track) -> Vec<String> {
    let Track::Pack { coder, rate, channels } = track else {
        return vec![format!("-c:a:{number}"), "copy".into()];
    };
    let mut all =
        vec![format!("-c:a:{number}"), (*coder).to_string(), format!("-b:a:{number}"), format!("{rate}k")];
    if *coder != "aac" {
        // (Others are not known to AC-3 and Opus.)
        all.extend([format!("-ar:a:{number}"), "48000".into()]);
    }
    if *channels > 0 {
        all.extend([format!("-ac:a:{number}"), channels.to_string()]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(codec: &str, channels: i32, rate: u64) -> Stream {
        Stream { codec: codec.into(), channels, rate, ..Stream::default() }
    }

    fn coder(track: &Stream, wish: Audio, form: Form) -> &'static str {
        match plan(track, wish, form) {
            Track::Copy => "copy",
            Track::Pack { coder, .. } => coder,
        }
    }

    #[test]
    fn as_in_the_script() {
        let smart = |codec, channels, rate| coder(&track(codec, channels, rate), Audio::Smart, Form::Mkv);
        assert_eq!(smart("aac", 2, 128_000), "copy");
        assert_eq!(smart("aac", 2, 320_000), "ac3");
        assert_eq!(smart("aac", 1, 64_000), "ac3");
        assert_eq!(smart("dts", 6, 1_500_000), "eac3");
        assert_eq!(smart("truehd", 8, 4_000_000), "aac");
        assert_eq!(smart("flac", 2, 100_000), "ac3");
        // Not known how large: packed.
        assert_eq!(smart("dts", 6, 0), "eac3");
        // 8.1: there is no coder.
        assert_eq!(smart("pcm_s16le", 9, 6_000_000), "copy");
        assert_eq!(coder(&track("aac", 2, 128_000), Audio::Convert, Form::Mkv), "ac3");
        assert_eq!(coder(&track("truehd", 8, 0), Audio::Copy, Form::Mkv), "copy");
        assert_eq!(coder(&track("truehd", 8, 0), Audio::Copy, Form::Mp4), "aac");
        assert_eq!(coder(&track("aac", 2, 128_000), Audio::Copy, Form::Webm), "libopus");
        let one = words(1, &plan(&track("aac", 1, 0), Audio::Smart, Form::Mkv)).join(" ");
        assert_eq!(one, "-c:a:1 ac3 -b:a:1 192k -ar:a:1 48000 -ac:a:1 2");
    }
}
