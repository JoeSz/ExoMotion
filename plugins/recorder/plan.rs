//! What ffmpeg is told: where the picture comes from, who packs it, which sounds. Only words, nothing runs here.
use std::path::PathBuf;

/// What is recorded.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Screen {
        handle: u64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Window {
        handle: u64,
    },
    /// A part of a screen; `cut`: so much is cut off at the left, top, right and bottom of the screen.
    Area {
        handle: u64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        cut: [i32; 4],
    },
}

/// How the picture is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Windows.Graphics.Capture: a window also when others lie over it; the pictures stay on the graphics card.
    Capture,
    /// The old way: slower, and a window only as it is seen.
    Gdi,
}

/// Who packs the pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coder {
    /// NVIDIA and AMD, with the pictures staying on the card.
    NvencOnCard,
    AmfOnCard,
    Nvenc,
    Amf,
    Qsv,
    MediaFoundation,
    /// The processor: works everywhere.
    X264,
}

pub const WAYS: [Way; 2] = [Way::Capture, Way::Gdi];
/// The best ones first.
pub const CODERS: [Coder; 7] = [
    Coder::NvencOnCard,
    Coder::AmfOnCard,
    Coder::Nvenc,
    Coder::Amf,
    Coder::Qsv,
    Coder::MediaFoundation,
    Coder::X264,
];

impl Way {
    pub fn name(self) -> &'static str {
        match self {
            Way::Capture => "capture",
            Way::Gdi => "gdi",
        }
    }

    pub fn from_name(name: &str) -> Option<Way> {
        WAYS.into_iter().find(|way| way.name() == name)
    }
}

impl Coder {
    /// For ExoMotion, which gives it back with `start`.
    pub fn name(self) -> &'static str {
        match self {
            Coder::NvencOnCard => "nvenc-on-card",
            Coder::AmfOnCard => "amf-on-card",
            Coder::Nvenc => "nvenc",
            Coder::Amf => "amf",
            Coder::Qsv => "qsv",
            Coder::MediaFoundation => "media-foundation",
            Coder::X264 => "x264",
        }
    }

    pub fn from_name(name: &str) -> Option<Coder> {
        CODERS.into_iter().find(|coder| coder.name() == name)
    }

    pub fn on_card(self) -> bool {
        matches!(self, Coder::NvencOnCard | Coder::AmfOnCard)
    }

    /// Whether it can be used with this way: pictures on the card come only from `Capture`.
    pub fn fits(self, way: Way) -> bool {
        way == Way::Capture || !self.on_card()
    }
}

/// A sound that comes through a pipe: 48000 Hz, two channels, f32.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub pipe: String,
}

#[derive(Clone, Debug)]
pub struct Wishes {
    pub source: Source,
    pub pointer: bool,
    pub fps: i32,
    /// 0 small files, 1 good, 2 best.
    pub quality: i32,
    pub tracks: Vec<Track>,
    pub target: PathBuf,
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

fn input(way: Way, wishes: &Wishes) -> Vec<String> {
    let (fps, pointer) = (wishes.fps, i32::from(wishes.pointer));
    match (way, &wishes.source) {
        (Way::Capture, source) => {
            let what = match source {
                Source::Screen { handle, .. } => format!("hmonitor={handle}"),
                Source::Window { handle } => format!("hwnd={handle}"),
                Source::Area { handle, cut: [left, top, right, bottom], .. } => format!(
                    "hmonitor={handle}:crop_left={left}:crop_top={top}:crop_right={right}:crop_bottom={bottom}"
                ),
            };
            // (Only even numbers can be packed: -2 rounds down to them.)
            let filter =
                format!("gfxcapture={what}:capture_cursor={pointer}:max_framerate={fps}:width=-2:height=-2");
            words(&format!("-f lavfi -i {filter}"))
        }
        (Way::Gdi, Source::Screen { x, y, width, height, .. } | Source::Area { x, y, width, height, .. }) => {
            let (width, height) = (width & !1, height & !1);
            words(&format!(
                "-f gdigrab -framerate {fps} -draw_mouse {pointer} -offset_x {x} -offset_y {y} \
                 -video_size {width}x{height} -i desktop"
            ))
        }
        (Way::Gdi, Source::Window { handle }) => {
            words(&format!("-f gdigrab -framerate {fps} -draw_mouse {pointer} -i hwnd={handle}"))
        }
    }
}

/// Between taking and packing. Windows only gives a picture when something has changed: `fps` fills the rest.
fn filter(way: Way, coder: Coder, fps: i32) -> String {
    match way {
        _ if coder.on_card() => format!("fps={fps}"),
        Way::Capture => format!("hwdownload,format=bgra,fps={fps},format=nv12"),
        Way::Gdi => format!("fps={fps},crop=trunc(iw/2)*2:trunc(ih/2)*2,format=nv12"),
    }
}

fn coder_words(coder: Coder, quality: i32, fps: i32) -> Vec<String> {
    let pick = |small, good, best| match quality {
        0 => small,
        1 => good,
        _ => best,
    };
    let text = match coder {
        Coder::NvencOnCard | Coder::Nvenc => {
            format!("-c:v h264_nvenc -preset p5 -rc vbr -b:v 0 -cq {}", pick(31, 25, 19))
        }
        Coder::AmfOnCard | Coder::Amf => {
            let q = pick(30, 24, 18);
            format!("-c:v h264_amf -quality balanced -rc cqp -qp_i {q} -qp_p {q}")
        }
        Coder::Qsv => format!("-c:v h264_qsv -preset medium -global_quality {}", pick(31, 25, 19)),
        Coder::MediaFoundation => {
            format!("-c:v h264_mf -hw_encoding 1 -rate_control quality -quality {}", pick(45, 65, 85))
        }
        Coder::X264 => format!("-c:v libx264 -preset veryfast -crf {}", pick(28, 23, 18)),
    };
    // A key picture every two seconds: jumping in it is quick.
    let mut all = words(&text);
    all.extend(["-g".into(), (fps * 2).to_string()]);
    all
}

const QUIET: &str = "-hide_banner -nostats -loglevel error -y";

/// Whether this way and this coder work here: a few pictures into nothing.
pub fn trial(way: Way, coder: Coder, source: &Source) -> Vec<String> {
    let wishes = Wishes {
        source: source.clone(),
        pointer: true,
        fps: 30,
        quality: 1,
        tracks: Vec::new(),
        target: PathBuf::new(),
    };
    let mut all = words(QUIET);
    all.extend(input(way, &wishes));
    all.extend(["-vf".into(), filter(way, coder, 30)]);
    all.extend(coder_words(coder, 1, 30));
    all.extend(words("-frames:v 5 -f null -"));
    all
}

/// The recording itself.
pub fn record(way: Way, coder: Coder, wishes: &Wishes) -> Vec<String> {
    let mut all = words(QUIET);
    // What is done is told ten times in five seconds.
    all.extend(words("-progress pipe:1 -stats_period 0.5"));
    all.extend(input(way, wishes));
    for track in &wishes.tracks {
        all.extend(words("-f f32le -ar 48000 -ac 2 -thread_queue_size 1024 -i"));
        all.push(track.pipe.clone());
    }
    all.extend(["-vf".into(), filter(way, coder, wishes.fps)]);
    let count = wishes.tracks.len();
    if count > 1 {
        // Most players only play the first track: it has everything, the single ones follow.
        let from: String = (1..=count).map(|number| format!("[{number}:a]")).collect();
        all.extend(["-filter_complex".into(), format!("{from}amix=inputs={count}:normalize=0[mix]")]);
    }
    all.extend(words("-map 0:v"));
    if count > 1 {
        all.extend(words("-map [mix]"));
    }
    for number in 1..=count {
        all.extend(["-map".into(), format!("{number}:a")]);
    }
    all.extend(coder_words(coder, wishes.quality, wishes.fps));
    if count > 0 {
        all.extend(words("-c:a aac -b:a 192k"));
        let first = usize::from(count > 1);
        for (number, track) in wishes.tracks.iter().enumerate() {
            all.extend([format!("-metadata:s:a:{}", number + first), format!("title={}", track.name)]);
        }
    }
    // Matroska can also be played when the computer stops in the middle.
    // It is written every second, so no more than that is lost.
    all.extend(words("-flush_packets 1 -cluster_time_limit 1000 -f matroska"));
    all.push(wishes.target.to_string_lossy().into_owned());
    all
}

/// Puts the parts of a recording together (`list`: a file with their names), or only packs one anew. Nothing is calculated again.
pub fn finish(list: Option<&str>, single: &str, target: &str) -> Vec<String> {
    let mut all = words(QUIET);
    match list {
        Some(list) => {
            all.extend(words("-f concat -safe 0 -i"));
            all.push(list.into());
        }
        None => all.extend(["-i".into(), single.into()]),
    }
    all.extend(words("-map 0 -c copy"));
    if target.ends_with(".mp4") {
        // (Its table of contents comes first: then it also begins at once on the web.)
        all.extend(words("-movflags +faststart"));
    }
    all.push(target.into());
    all
}

/// The names of the parts, as `-f concat` wants them.
pub fn list_of(parts: &[PathBuf]) -> String {
    let line = |part: &PathBuf| {
        format!("file '{}'\n", part.to_string_lossy().replace('\\', "/").replace('\'', "'\\''"))
    };
    parts.iter().map(line).collect()
}

/// One line of `-progress`: the seconds that are recorded, or the size in bytes.
#[derive(Debug, PartialEq)]
pub enum Told {
    Time(f64),
    Size(u64),
    Dropped(u64),
}

pub fn told(line: &str) -> Option<Told> {
    let (name, value) = line.split_once('=')?;
    let number = || value.trim().parse::<u64>().ok();
    match name {
        "out_time_us" => Some(Told::Time(number()? as f64 / 1e6)),
        "total_size" => Some(Told::Size(number()?)),
        "drop_frames" => Some(Told::Dropped(number()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wishes(source: Source, tracks: usize) -> Wishes {
        let track =
            |number| Track { name: format!("Track {number}"), pipe: format!(r"\\.\pipe\exo-{number}") };
        Wishes {
            source,
            pointer: false,
            fps: 60,
            quality: 1,
            tracks: (0..tracks).map(track).collect(),
            target: "C:/a b/x.mkv".into(),
        }
    }

    const SCREEN: Source = Source::Screen { handle: 65537, x: -1920, y: 0, width: 1921, height: 1081 };

    fn text(words: Vec<String>) -> String {
        words.join(" ")
    }

    #[test]
    fn a_screen_on_the_card() {
        let all = text(record(Way::Capture, Coder::NvencOnCard, &wishes(SCREEN, 0)));
        assert!(
            all.contains("gfxcapture=hmonitor=65537:capture_cursor=0:max_framerate=60:width=-2:height=-2")
        );
        assert!(all.contains("-vf fps=60 -map 0:v -c:v h264_nvenc") && !all.contains("hwdownload"), "{all}");
        assert!(!all.contains("-c:a") && all.ends_with("-f matroska C:/a b/x.mkv"));
    }

    #[test]
    fn the_old_way_has_even_sizes_and_a_place() {
        let all = text(record(Way::Gdi, Coder::X264, &wishes(SCREEN, 0)));
        assert!(all.contains("-offset_x -1920 -offset_y 0 -video_size 1920x1080 -i desktop"), "{all}");
        let all = text(record(Way::Gdi, Coder::X264, &wishes(Source::Window { handle: 77 }, 0)));
        assert!(all.contains("-i hwnd=77 ") && all.contains("crop=trunc(iw/2)*2"), "{all}");
    }

    #[test]
    fn one_sound_is_alone_two_are_also_mixed() {
        let all = text(record(Way::Gdi, Coder::X264, &wishes(SCREEN, 1)));
        assert!(
            all.contains("-map 0:v -map 1:a -c:v") && all.contains("-metadata:s:a:0 title=Track 0"),
            "{all}"
        );
        let all = text(record(Way::Gdi, Coder::X264, &wishes(SCREEN, 2)));
        assert!(all.contains("[1:a][2:a]amix=inputs=2:normalize=0[mix]"));
        assert!(
            all.contains("-map 0:v -map [mix] -map 1:a -map 2:a")
                && all.contains("-metadata:s:a:2 title=Track 1")
        );
    }

    #[test]
    fn only_what_can_go_together() {
        assert!(Coder::NvencOnCard.fits(Way::Capture) && !Coder::NvencOnCard.fits(Way::Gdi));
        assert!(Coder::X264.fits(Way::Gdi));
        assert!(CODERS.into_iter().all(|coder| Coder::from_name(coder.name()) == Some(coder)));
        assert!(WAYS.into_iter().all(|way| Way::from_name(way.name()) == Some(way)));
        assert!(text(trial(Way::Capture, Coder::Qsv, &SCREEN)).ends_with("-frames:v 5 -f null -"));
    }

    #[test]
    fn a_part_of_the_screen() {
        let area =
            Source::Area { handle: 5, x: 100, y: 50, width: 640, height: 480, cut: [100, 50, 1180, 550] };
        let all = text(record(Way::Capture, Coder::X264, &wishes(area.clone(), 0)));
        assert!(
            all.contains("hmonitor=5:crop_left=100:crop_top=50:crop_right=1180:crop_bottom=550:"),
            "{all}"
        );
        let all = text(record(Way::Gdi, Coder::X264, &wishes(area, 0)));
        assert!(all.contains("-offset_x 100 -offset_y 50 -video_size 640x480 -i desktop"), "{all}");
    }

    #[test]
    fn parts_are_put_together() {
        let parts = ["C:\\Videos\\it's one.mkv".into(), "C:\\Videos\\two.mkv".into()];
        assert_eq!(list_of(&parts), "file 'C:/Videos/it'\\''s one.mkv'\nfile 'C:/Videos/two.mkv'\n");
        let all = text(finish(Some("l.txt"), "", "out.mp4"));
        assert!(
            all.ends_with("-f concat -safe 0 -i l.txt -map 0 -c copy -movflags +faststart out.mp4"),
            "{all}"
        );
        assert!(text(finish(None, "a.mkv", "b.mkv")).ends_with("-i a.mkv -map 0 -c copy b.mkv"));
    }

    #[test]
    fn what_ffmpeg_tells() {
        assert_eq!(told("out_time_us=2500000"), Some(Told::Time(2.5)));
        assert_eq!(told("total_size=4096"), Some(Told::Size(4096)));
        assert_eq!(told("out_time_us=N/A"), None);
        assert_eq!(told("progress=continue"), None);
    }
}
