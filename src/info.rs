//! The values of the panel "File information", as people read them.
use crate::player::{clock, State};
use crate::tracks::{channel_name, codec, Kind};
use crate::Info;

pub fn info(state: &State) -> Info {
    let text = |name: &str| state.details.get(name).map(String::as_str).unwrap_or_default();
    let number = |name: &str| text(name).parse::<f64>().ok().filter(|number| *number > 0.0);
    let join = |parts: Vec<Option<String>>| {
        parts.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ")
    };
    let size = number("width").zip(number("height")).map(|(width, height)| format!("{width} × {height}"));
    let gamma = match text("video-params/gamma") {
        "pq" => "HDR (PQ)",
        "hlg" => "HDR (HLG)",
        _ => "",
    };
    Info {
        file: state.file.clone().unwrap_or_default().into(),
        container: join(vec![
            Some(text("file-format").replace(',', "/")),
            number("file-size").map(bytes),
            (state.duration > 0.0).then(|| clock(state.duration)),
        ])
        .into(),
        video: join(vec![
            Some(text("video-format").to_uppercase()),
            size,
            number("container-fps").map(|fps| format!("{} fps", short(fps))),
            number("video-bitrate").map(bits),
        ])
        .into(),
        colours: join(vec![
            Some(gamma.into()),
            Some(text("video-params/primaries").into()),
            Some(text("video-params/pixelformat").into()),
        ])
        .into(),
        decoder: match text("hwdec-current") {
            "" | "no" => "",
            name => name,
        }
        .into(),
        sound: join(vec![
            state.chosen(Kind::Audio).map(|_| codec(text("audio-codec-name"))),
            number("audio-params/channel-count").map(|count| channel_name(count as i64)),
            number("audio-params/samplerate").map(|rate| format!("{} kHz", short(rate / 1000.0))),
            number("audio-bitrate").map(bits),
        ])
        .into(),
        untouched: state.untouched_sound(),
        lost: text("frame-drop-count").into(),
    }
}

/// 23.976, 25: no more digits than needed.
fn short(number: f64) -> String {
    let text = format!("{number:.3}");
    text.trim_end_matches('0').trim_end_matches('.').into()
}

fn bytes(size: f64) -> String {
    match size {
        size if size >= 1e9 => format!("{:.2} GB", size / 1e9),
        size if size >= 1e6 => format!("{:.1} MB", size / 1e6),
        size => format!("{:.0} kB", size / 1e3),
    }
}

fn bits(rate: f64) -> String {
    match rate {
        rate if rate >= 1e6 => format!("{:.1} Mbit/s", rate / 1e6),
        rate => format!("{:.0} kbit/s", rate / 1e3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!([short(23.976_023), short(25.0), short(44.1)], ["23.976", "25", "44.1"]);
        assert_eq!([bytes(107_374_182_400.0), bytes(5_300_000.0)], ["107.37 GB", "5.3 MB"]);
        assert_eq!([bits(12_340_000.0), bits(448_000.0)], ["12.3 Mbit/s", "448 kbit/s"]);
    }

    #[test]
    fn what_is_not_known_is_left_out() {
        let mut state = State { file: Some("/a.mp3".into()), ..State::default() };
        state.details.insert("file-format".into(), "mp3".into());
        let info = info(&state);
        assert_eq!((info.container.as_str(), info.video.as_str(), info.sound.as_str()), ("mp3", "", ""));
    }
}
