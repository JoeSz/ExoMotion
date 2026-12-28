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
    /// `mode`: size and form of its pictures, as words for ffmpeg.
    Camera {
        id: String,
        mode: Vec<String>,
    },
    /// Wayland: what the user chooses in the window of the desktop.
    #[cfg_attr(windows, allow(dead_code))]
    Portal,
    /// Pictures without a head (NV12) from a named pipe: that is what comes out of `Portal`.
    #[cfg_attr(windows, allow(dead_code))]
    Pipe {
        path: PathBuf,
        width: i32,
        height: i32,
    },
}

/// Not a real camera but moving pictures of ffmpeg, for trials.
pub const TEST_CAMERA: &str = "test";

/// How the picture is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Windows.Graphics.Capture: a window also when others lie over it; the pictures stay on the graphics card.
    Capture,
    /// The old way: slower, and a window only as it is seen.
    Gdi,
    /// Linux with X11, or XLibre.
    X11,
    /// Linux with Wayland: through the desktop and PipeWire (linux/portal.rs).
    Portal,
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
    /// Linux: AMD and Intel.
    Vaapi,
    /// The processor: works everywhere.
    X264,
}

/// Those that are tried by themselves on this system.
pub const WAYS: &[Way] = if cfg!(windows) { &[Way::Capture, Way::Gdi] } else { &[Way::X11] };
const ALL_WAYS: [Way; 4] = [Way::Capture, Way::Gdi, Way::X11, Way::Portal];
/// The best ones first.
pub const CODERS: &[Coder] = if cfg!(windows) {
    &[
        Coder::NvencOnCard,
        Coder::AmfOnCard,
        Coder::Nvenc,
        Coder::Amf,
        Coder::Qsv,
        Coder::MediaFoundation,
        Coder::X264,
    ]
} else {
    &[Coder::Nvenc, Coder::Vaapi, Coder::X264]
};
const ALL_CODERS: [Coder; 8] = [
    Coder::NvencOnCard,
    Coder::AmfOnCard,
    Coder::Nvenc,
    Coder::Amf,
    Coder::Qsv,
    Coder::MediaFoundation,
    Coder::Vaapi,
    Coder::X264,
];

impl Way {
    pub fn name(self) -> &'static str {
        match self {
            Way::Capture => "capture",
            Way::Gdi => "gdi",
            Way::X11 => "x11",
            Way::Portal => "portal",
        }
    }

    pub fn from_name(name: &str) -> Option<Way> {
        ALL_WAYS.into_iter().find(|way| way.name() == name)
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
            Coder::Vaapi => "vaapi",
            Coder::X264 => "x264",
        }
    }

    pub fn from_name(name: &str) -> Option<Coder> {
        ALL_CODERS.into_iter().find(|coder| coder.name() == name)
    }

    pub fn on_card(self) -> bool {
        matches!(self, Coder::NvencOnCard | Coder::AmfOnCard)
    }

    /// The same for pictures that do not come from the card.
    fn off_card(self) -> Coder {
        match self {
            Coder::NvencOnCard => Coder::Nvenc,
            Coder::AmfOnCard => Coder::Amf,
            other => other,
        }
    }

    /// Whether it can be used with this way: pictures on the card come only from `Capture`.
    pub fn fits(self, way: Way) -> bool {
        way == Way::Capture || !self.on_card()
    }
}

/// A sound: its name for people, and the words with which ffmpeg takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub input: Vec<String>,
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
    /// Not one file but many short ones; `target` has a %06d for their numbers.
    pub pieces: bool,
}

/// So many seconds a piece is long.
pub const PIECE: u32 = 4;

/// So many pieces are needed for these minutes.
pub fn enough(minutes: u32) -> usize {
    (minutes * 60).div_ceil(PIECE) as usize
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

/// For a `Source::Camera`.
pub fn camera_input(source: &Source) -> Vec<String> {
    match source {
        Source::Camera { id, .. } if id == TEST_CAMERA => {
            words("-re -f lavfi -i testsrc2=size=640x480:rate=30")
        }
        Source::Camera { id, mode } => {
            let windows = cfg!(any(windows, test));
            let from = if windows { "-f dshow -rtbufsize 200M" } else { "-f v4l2" };
            let mut all = words(&format!("{from} -thread_queue_size 64"));
            all.extend(mode.iter().cloned());
            all.extend(["-i".into(), if windows { format!("video={id}") } else { id.clone() }]);
            all
        }
        _ => Vec::new(),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// What `-list_devices` of dshow tells: how ffmpeg finds each camera again, and its name.
pub fn cameras(told: &str) -> Vec<(String, String)> {
    let quoted = |line: &str| Some(line.split_once('"')?.1.rsplit_once('"')?.0.to_string());
    let mut all: Vec<(String, String)> = Vec::new();
    let mut is_camera = false;
    for line in told.lines() {
        if line.contains("Alternative name") {
            // (Two of the same kind have the same name, but not the same alternative name.)
            if let (true, Some(last), Some(id)) = (is_camera, all.last_mut(), quoted(line)) {
                last.0 = id;
            }
            is_camera = false;
        } else if let Some(name) = quoted(line) {
            // (Some give sound as well: "(audio, video)".)
            is_camera = line.rsplit_once('"').is_some_and(|(_, kind)| kind.contains("video"));
            if is_camera {
                all.push((name.clone(), name));
            }
        }
    }
    all
}

#[cfg_attr(not(windows), allow(dead_code))]
/// What `-list_options` of dshow tells: the largest picture up to this size that comes at least 24 times a second. Empty: as the
/// camera likes it.
pub fn best_mode(told: &str, most: (u32, u32)) -> Vec<String> {
    let after = |text: &str, name: &str| {
        Some(text.split_once(name)?.1.split_whitespace().next()?.trim_end_matches(')').to_string())
    };
    let one = |line: &str| {
        let largest = line.split_once(" max ")?.1;
        let (width, height) = {
            let size = after(largest, "s=")?;
            let (width, height) = size.split_once('x')?;
            (width.parse::<u32>().ok()?, height.parse::<u32>().ok()?)
        };
        let good = after(largest, "fps=")?.parse::<f64>().ok()? >= 24.0;
        let form = match (after(line, "vcodec="), after(line, "pixel_format=")) {
            (Some(coder), _) => ["-vcodec".to_string(), coder],
            (None, Some(form)) => ["-pixel_format".to_string(), form],
            _ => return None,
        };
        (good && width <= most.0 && height <= most.1).then_some((width * height, (width, height), form))
    };
    // (Of the same size the first one: `max_by_key` would take the last.)
    let best = told.lines().filter_map(one).rev().max_by_key(|(size, ..)| *size);
    best.map(|(_, (width, height), [name, form])| {
        vec![name, form, "-video_size".into(), format!("{width}x{height}")]
    })
    .unwrap_or_default()
}

fn input(way: Way, wishes: &Wishes) -> Vec<String> {
    let (fps, pointer) = (wishes.fps, i32::from(wishes.pointer));
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    match (way, &wishes.source) {
        (_, Source::Pipe { path, width, height }) => {
            let mut all = words(&format!(
                "-f rawvideo -pixel_format nv12 -video_size {width}x{height} -framerate {fps} \
                 -use_wallclock_as_timestamps 1 -thread_queue_size 8 -i"
            ));
            all.push(path.to_string_lossy().into_owned());
            all
        }
        // Which coder works is found out without asking the user.
        (Way::Portal, _) | (_, Source::Portal) => words(&format!("-f lavfi -i testsrc2=size=1280x720:rate={fps}")),
        (Way::X11, Source::Screen { x, y, width, height, .. } | Source::Area { x, y, width, height, .. }) => {
            let (width, height) = (width & !1, height & !1);
            words(&format!(
                "-f x11grab -framerate {fps} -draw_mouse {pointer} -video_size {width}x{height} \
                 -thread_queue_size 64 -i {display}+{x},{y}"
            ))
        }
        (Way::X11, Source::Window { handle }) => words(&format!(
            "-f x11grab -framerate {fps} -draw_mouse {pointer} -window_id {handle} -thread_queue_size 64 -i {display}"
        )),
        (Way::X11, camera @ Source::Camera { .. }) => camera_input(camera),
        (Way::Capture, source) => {
            let what = match source {
                Source::Screen { handle, .. } => format!("hmonitor={handle}"),
                // (Made larger or smaller meanwhile: it is fitted into the first size, nothing is cut off.)
                Source::Window { handle } => format!("hwnd={handle}:resize_mode=scale_aspect"),
                Source::Area { handle, cut: [left, top, right, bottom], .. } => format!(
                    "hmonitor={handle}:crop_left={left}:crop_top={top}:crop_right={right}:crop_bottom={bottom}"
                ),
                // (Those of Linux were taken above.)
                Source::Camera { .. } | Source::Portal | Source::Pipe { .. } => return camera_input(source),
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
        (Way::Gdi, camera @ Source::Camera { .. }) => camera_input(camera),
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
        _ => {
            let up = if coder == Coder::Vaapi { ",hwupload" } else { "" };
            format!("fps={fps},crop=trunc(iw/2)*2:trunc(ih/2)*2,format=nv12{up}")
        }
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
        Coder::Vaapi => format!("-c:v h264_vaapi -rc_mode CQP -qp {}", pick(30, 24, 18)),
        Coder::X264 => format!("-c:v libx264 -preset veryfast -crf {}", pick(28, 23, 18)),
    };
    // A key picture every two seconds: jumping in it is quick.
    let mut all = words(&text);
    all.extend(["-g".into(), (fps * 2).to_string()]);
    all
}

/// The graphics card that VAAPI shall use: the first one that draws.
fn card(coder: Coder) -> Vec<String> {
    if coder != Coder::Vaapi {
        return Vec::new();
    }
    let all = std::fs::read_dir("/dev/dri").into_iter().flatten().flatten();
    let mut all: Vec<_> =
        all.map(|one| one.path()).filter(|path| path.to_string_lossy().contains("renderD")).collect();
    all.sort();
    let first = all.first().map_or("/dev/dri/renderD128".into(), |path| path.to_string_lossy().into_owned());
    vec!["-vaapi_device".into(), first]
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
        pieces: false,
    };
    let mut all = words(QUIET);
    all.extend(card(coder));
    all.extend(input(way, &wishes));
    all.extend(["-vf".into(), filter(way, coder, 30)]);
    all.extend(coder_words(coder, 1, 30));
    all.extend(words("-frames:v 5 -f null -"));
    all
}

/// The recording itself.
pub fn record(way: Way, coder: Coder, wishes: &Wishes) -> Vec<String> {
    // (The pictures of a camera come as those of the old way: not from the card.)
    let (way, coder) = match wishes.source {
        Source::Camera { .. } if way != Way::X11 => (Way::Gdi, coder.off_card()),
        _ => (way, coder),
    };
    let mut all = words(QUIET);
    // What is done is told ten times in five seconds.
    all.extend(words("-progress pipe:1 -stats_period 0.5"));
    all.extend(card(coder));
    all.extend(input(way, wishes));
    for track in &wishes.tracks {
        all.extend(track.input.iter().cloned());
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
    if wishes.pieces {
        all.extend(words(&format!(
            "-f segment -segment_time {PIECE} -segment_format matroska -reset_timestamps 1"
        )));
    } else {
        all.extend(words("-flush_packets 1 -cluster_time_limit 1000 -f matroska"));
    }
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
        let track = |number| Track {
            name: format!("Track {number}"),
            input: vec!["-i".into(), format!("pipe{number}")],
        };
        Wishes {
            source,
            pointer: false,
            fps: 60,
            quality: 1,
            tracks: (0..tracks).map(track).collect(),
            target: "C:/a b/x.mkv".into(),
            pieces: false,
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
        assert!(ALL_CODERS.into_iter().all(|coder| Coder::from_name(coder.name()) == Some(coder)));
        assert!(ALL_WAYS.into_iter().all(|way| Way::from_name(way.name()) == Some(way)));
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
    fn linux() {
        let all = text(record(Way::X11, Coder::Vaapi, &wishes(SCREEN, 1)));
        assert!(all.contains("-f x11grab -framerate 60 -draw_mouse 0 -video_size 1920x1080 "), "{all}");
        assert!(
            all.contains("+-1920,0 -i pipe0 -vf fps=60,") && all.contains("format=nv12,hwupload "),
            "{all}"
        );
        assert!(all.contains("-vaapi_device /dev/dri/renderD"), "{all}");
        let all = text(record(Way::X11, Coder::X264, &wishes(Source::Window { handle: 77 }, 0)));
        assert!(all.contains("-window_id 77 "), "{all}");
        let pipe = Source::Pipe { path: "/run/a b".into(), width: 640, height: 360 };
        let all = record(Way::Portal, Coder::X264, &wishes(pipe, 0));
        assert!(
            all.contains(&"/run/a b".into()) && text(all).contains("-pixel_format nv12 -video_size 640x360")
        );
        assert!(text(trial(Way::Portal, Coder::Nvenc, &Source::Portal)).contains("testsrc2"));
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
    fn the_last_minutes_are_pieces() {
        let mut wishes = wishes(SCREEN, 1);
        (wishes.pieces, wishes.target) = (true, "C:/t/%06d.mkv".into());
        let all = text(record(Way::Gdi, Coder::X264, &wishes));
        assert!(
            all.contains("-segment_time 4 ") && all.ends_with("-reset_timestamps 1 C:/t/%06d.mkv"),
            "{all}"
        );
        // (A piece can only begin with a key picture.)
        assert!(all.contains("-g 120 ") && !all.contains("cluster_time_limit"), "{all}");
        assert_eq!((enough(1), enough(30)), (15, 450));
    }

    #[test]
    fn cameras_and_what_they_can() {
        let told = r#"[dshow @ 01] "HD Webcam" (video)
[dshow @ 01]   Alternative name "@device_pnp_\\?\usb#vid_1"
[dshow @ 01] "OBS Virtual Camera" (none)
[dshow @ 01]   Alternative name "@device_sw_{8}"
[dshow @ 01] "Mikrofon (HD Webcam)" (audio)
[dshow @ 01]   Alternative name "@device_cm_{3}"
[dshow @ 01] "Capture" (audio, video)
x: Immediate exit requested"#;
        let found = cameras(told);
        assert_eq!(found[0], (r"@device_pnp_\\?\usb#vid_1".into(), "HD Webcam".into()));
        assert_eq!((found.len(), found[1].0.as_str()), (2, "Capture"));
        let told = "[dshow @ 01]   pixel_format=yuyv422  min s=640x480 fps=5 max s=640x480 fps=30\n\
            [dshow @ 01]   pixel_format=yuyv422  min s=1920x1080 fps=5 max s=1920x1080 fps=5\n\
            [dshow @ 01]   vcodec=mjpeg  min s=1280x720 fps=30 max s=1280x720 fps=30.0003\n\
            [dshow @ 01]   vcodec=mjpeg  min s=1280x720 fps=30 max s=1280x720 fps=30.0003 (pc, bt470bg/bt709)\n\
            [dshow @ 01]   vcodec=mjpeg  min s=3840x2160 fps=30 max s=3840x2160 fps=30\n";
        assert_eq!(best_mode(told, (1920, 1080)).join(" "), "-vcodec mjpeg -video_size 1280x720");
        assert_eq!(best_mode(told, (640, 480)).join(" "), "-pixel_format yuyv422 -video_size 640x480");
        assert!(best_mode("nothing", (1920, 1080)).is_empty());
        let source = Source::Camera { id: "@a b".into(), mode: best_mode(told, (1920, 1080)) };
        let all = record(Way::Capture, Coder::NvencOnCard, &wishes(source, 0));
        assert!(all.contains(&"video=@a b".into()) && all.contains(&"h264_nvenc".into()));
        assert!(!text(all).contains("hwdownload"));
    }

    #[test]
    fn what_ffmpeg_tells() {
        assert_eq!(told("out_time_us=2500000"), Some(Told::Time(2.5)));
        assert_eq!(told("total_size=4096"), Some(Told::Size(4096)));
        assert_eq!(told("out_time_us=N/A"), None);
        assert_eq!(told("progress=continue"), None);
    }
}
