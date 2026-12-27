//! Saving a live stream while it is watched, or not: ffmpeg writes down what comes, as it is. (mpv could do it, too, but calls that experimental
//! itself: "output files might be broken".) So the file has the full size of the stream, whatever the window does.
use std::path::{Path, PathBuf};

/// Where a stream really comes from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub live: bool,
    /// The picture and the sound may come from two addresses.
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub address: String,
    pub headers: Vec<(String, String)>,
}

/// What yt-dlp has told about a page (JSON).
pub fn page(told: &serde_json::Value) -> Page {
    let part = |from: &serde_json::Value| {
        let address = from["url"].as_str().filter(|address| crate::web::is_address(address))?;
        let headers = from["http_headers"].as_object().into_iter().flatten();
        let good = |text: &str| !text.contains(['\r', '\n']);
        let headers = headers.filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string())));
        Some(Part {
            address: address.into(),
            headers: headers.filter(|(name, value)| good(name) && good(value)).collect(),
        })
    };
    let parts: Vec<Part> = match told["requested_formats"].as_array() {
        Some(formats) => formats.iter().filter_map(part).collect(),
        None => part(told).into_iter().collect(),
    };
    Page { live: told["is_live"].as_bool().unwrap_or(false), parts }
}

/// How an address is saved.
#[derive(Debug, PartialEq)]
pub enum Way {
    /// By ffmpeg, until it is stopped or there is nothing more.
    Stream(Vec<Part>),
    /// By yt-dlp: a video with an end, loaded as quickly as it goes.
    Video,
}

/// `page`: what yt-dlp has told about this address; nothing if mpv has opened it itself.
pub fn way(address: &str, page: Option<&Page>) -> Way {
    match page {
        Some(page) if page.live && !page.parts.is_empty() => return Way::Stream(page.parts.clone()),
        Some(_) => return Way::Video,
        None => {}
    }
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let endings = [&crate::files::VIDEOS[..], &crate::files::SOUND].concat();
    if address.starts_with("http") && crate::files::is_one_of(path, &endings) {
        return Way::Video;
    }
    Way::Stream(vec![Part { address: address.into(), headers: Vec::new() }])
}

/// The words for ffmpeg. It takes the best picture and the best sound of what there is.
pub fn words(parts: &[Part], target: &Path) -> Vec<String> {
    let mut all: Vec<String> = "-hide_banner -nostats -loglevel error -progress pipe:1 -stats_period 1 -n"
        .split(' ')
        .map(String::from)
        .collect();
    for part in parts {
        let protocol = part.address.split("://").next().unwrap_or_default().to_lowercase();
        let more = match protocol.as_str() {
            // (Without packets that get lost on the way.)
            "rtsp" | "rtsps" => "-rtsp_transport tcp",
            // A short trouble of the network is no end.
            "http" | "https" => {
                "-rw_timeout 20000000 -reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 10"
            }
            _ => "",
        };
        all.extend(more.split_whitespace().map(String::from));
        if protocol.starts_with("http") && !part.headers.is_empty() {
            let headers = part.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n"));
            all.extend(["-headers".into(), headers.collect()]);
        }
        all.extend(["-i".into(), part.address.clone()]);
    }
    // (Written every second: what is there can also be played when the computer stops in the middle.)
    all.extend(
        "-c copy -avoid_negative_ts make_zero -flush_packets 1 -cluster_time_limit 1000 -f matroska"
            .split(' ')
            .map(String::from),
    );
    all.push(target.to_string_lossy().into_owned());
    all
}

/// A file that is not there yet.
pub fn target(folder: &Path, title: &str) -> PathBuf {
    // (Without a title it is the end of the address.)
    let title = [".m3u8", ".m3u", ".mpd"].iter().find_map(|end| title.strip_suffix(end)).unwrap_or(title);
    let good =
        |letter: char| if letter.is_control() || r#"<>:"/\|?*"#.contains(letter) { ' ' } else { letter };
    let name: String =
        title.chars().map(good).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(120).collect();
    let name = match name.trim_matches(['.', ' ']) {
        "" => "ExoMotion",
        name => name,
    };
    let mut numbers = 1..;
    loop {
        let number = numbers.next().unwrap_or(0);
        let file =
            folder.join(if number == 1 { format!("{name}.mkv") } else { format!("{name} ({number}).mkv") });
        if !file.exists() {
            return file;
        }
    }
}

/// How far it is, out of the lines of ffmpeg.
#[derive(Debug, Default, PartialEq)]
pub struct Progress {
    seconds: f64,
    bytes: f64,
}

impl Progress {
    /// Gives a text when there is something new: "0:12:31, 240.0 MB".
    pub fn hear(&mut self, line: &str) -> Option<String> {
        let (name, value) = line.split_once('=')?;
        match name {
            "out_time_us" => {
                self.seconds = value.trim().parse::<f64>().map_or(self.seconds, |time| (time / 1e6).max(0.0))
            }
            "total_size" => self.bytes = value.trim().parse().unwrap_or(self.bytes),
            "progress" => {
                return Some(format!(
                    "{}, {}",
                    crate::player::clock(self.seconds),
                    crate::info::bytes(self.bytes)
                ))
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_page_tells() {
        let two = serde_json::json!({ "is_live": true, "url": "https://x/all", "requested_formats": [
            { "url": "https://a/v.m3u8", "http_headers": { "User-Agent": "Mozilla", "Bad": "a\r\nHost: b" } }, { "url": "https://a/s.m3u8" }] });
        let page = super::page(&two);
        assert!(page.live && page.parts.len() == 2);
        assert_eq!(page.parts[0].headers, [("User-Agent".to_string(), "Mozilla".to_string())]);
        let one = super::page(&serde_json::json!({ "url": "https://a/v.mp4" }));
        assert_eq!((one.live, one.parts.len()), (false, 1));
        assert_eq!(super::page(&serde_json::json!({ "is_live": true, "url": "/etc/passwd" })).parts, []);
    }

    #[test]
    fn who_saves_it() {
        let live = Page {
            live: true,
            parts: vec![Part { address: "https://a/v.m3u8".into(), headers: Vec::new() }],
        };
        assert_eq!(way("https://site/watch", Some(&live)), Way::Stream(live.parts.clone()));
        assert_eq!(way("https://site/watch", Some(&Page { live: false, ..live.clone() })), Way::Video);
        assert_eq!(way("https://a/film.mp4?x=1", None), Way::Video);
        for stream in ["rtsp://10.0.0.5/live", "https://a/v.m3u8?x", "http://radio:8000/"] {
            assert!(
                matches!(way(stream, None), Way::Stream(parts) if parts[0].address == stream),
                "{stream}"
            );
        }
    }

    #[test]
    fn the_words() {
        let headers = vec![("A".to_string(), "b".to_string()), ("C".to_string(), "d".to_string())];
        let parts = [
            Part { address: "https://a/v".into(), headers },
            Part { address: "rtsp://b".into(), headers: vec![] },
        ];
        let all = words(&parts, Path::new("x.mkv")).join(" ");
        assert!(all.contains("-reconnect_delay_max 10 -headers A: b\r\nC: d\r\n -i https://a/v -rtsp_transport tcp -i rtsp://b -c copy -avoid"), "{all}");
        assert!(all.ends_with("-f matroska x.mkv"), "{all}");
    }

    #[test]
    fn names_and_progress() {
        let folder = std::env::temp_dir().join(format!("exo-live-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(target(&folder, " A: b/c?  \n Ő. "), folder.join("A b c Ő.mkv"));
        std::fs::write(folder.join("X.mkv"), "").unwrap();
        assert_eq!(
            (target(&folder, "X"), target(&folder, "..")),
            (folder.join("X (2).mkv"), folder.join("ExoMotion.mkv"))
        );
        assert_eq!(target(&folder, "live.m3u8"), folder.join("live.mkv"));
        std::fs::remove_dir_all(&folder).unwrap();
        let mut progress = Progress::default();
        let told: Vec<String> = [
            "out_time_us=N/A",
            "total_size=240000000",
            "out_time_us=751000000",
            "speed=1x",
            "progress=continue",
        ]
        .iter()
        .filter_map(|line| progress.hear(line))
        .collect();
        assert_eq!(told, ["12:31, 240.0 MB"]);
    }
}
