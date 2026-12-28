//! Converts a file. The rules and the usual values are those of the owner's script convert_videos.sh.
use crate::cut::{span_times, span_words, Tools};
use crate::names::{ending, folder, list, stem, unfinished, Between};
use crate::plus::{self, Film};
use crate::probe::{light, look, File, Kind, Stream};
use crate::run::{command, run_in, Broken, Now, Signals};
use crate::sound;
use crate::talk_cutter::{Form, Hdr, Job, Note, Span, Speed, Video, Wishes};
use std::path::{Path, PathBuf};

/// The files that a folder is searched for.
const VIDEOS: [&str; 16] = [
    "mkv", "mp4", "m4v", "avi", "mov", "ts", "m2ts", "mts", "webm", "wmv", "flv", "mpg", "mpeg", "vob",
    "ogv", "mxf",
];
/// Files that are ready are called "film_q24.done.mkv"; so the script finds them, too.
const DONE: &str = ".done";

/// All videos of a folder, by name; without those that were made here.
pub fn videos(folder: &Path, below: bool) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // (A link to a folder is not followed: it may lead back.)
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() && below && !name.starts_with('.') {
                folders.push(path);
            } else if !kind.is_dir()
                && !name.starts_with('.')
                && VIDEOS.contains(&ending(&path).as_str())
                && !name.contains(".done.")
                && !name.contains(".part.")
            {
                all.push(path);
            }
        }
    }
    all.sort_by(|a, b| natord::compare_ignore_case(&a.to_string_lossy(), &b.to_string_lossy()));
    all
}

/// Width, height, from the left, from above.
type Bars = [i32; 4];

/// Narrower bars are only dirt at the edge.
const NARROW: i32 = 8;

/// The largest picture that was seen anywhere. `None`: nothing to cut off.
fn without_bars(seen: &[Bars], width: i32, height: i32) -> Option<Bars> {
    let good = seen.iter().filter(|[wide, high, x, y]| *wide > 0 && *high > 0 && *x >= 0 && *y >= 0);
    let mut around = None;
    for [wide, high, x, y] in good {
        let [left, top, right, bottom] = around.unwrap_or([*x, *y, x + wide, y + high]);
        around = Some([left.min(*x), top.min(*y), right.max(x + wide), bottom.max(y + high)]);
    }
    let [left, top, right, bottom] = around?;
    // Only even numbers can be packed: one more line of the bar is better than one less of the picture.
    let (left, top) = (left & !1, top & !1);
    let (wide, high) = ((right.min(width) - left + 1) & !1, (bottom.min(height) - top + 1) & !1);
    let (wide, high) = (wide.min((width - left) & !1), high.min((height - top) & !1));
    (width - wide >= NARROW || height - high >= NARROW).then_some([wide, high, left, top])
}

/// Looks at six places of the film.
fn find_bars(tools: &Tools, path: &Path, video: &Stream, seconds: f64) -> Option<Bars> {
    let mut seen = Vec::new();
    for place in 0..6 {
        let at = seconds * (0.1 + 0.8 * f64::from(place) / 5.0);
        let told = command(&tools.ffmpeg)
            .args(["-nostdin", "-hide_banner", "-ss", &format!("{at:.3}"), "-i"])
            .arg(path)
            .args(["-map", &format!("0:{}", video.index), "-frames:v", "30", "-an", "-sn", "-dn"])
            .args(["-vf", "cropdetect=limit=0.094:round=2:reset=0", "-f", "null", "-"])
            .output();
        let text = told.map(|told| String::from_utf8_lossy(&told.stderr).into_owned()).unwrap_or_default();
        // (The last one is about all pictures until then.)
        let last = text.lines().rev().find_map(|line| line.split_once("crop=")).map(|(_, crop)| crop.trim());
        let numbers: Vec<i32> =
            last.unwrap_or_default().split(':').filter_map(|number| number.parse().ok()).collect();
        seen.extend(Bars::try_from(numbers).ok());
    }
    without_bars(&seen, video.width, video.height)
}

/// Packing with the graphics card: the first one that works.
pub fn find_card(ffmpeg: &Path) -> Option<&'static str> {
    let all: &[&'static str] = if cfg!(windows) {
        &["hevc_nvenc", "hevc_amf", "hevc_qsv"]
    } else if cfg!(target_os = "macos") {
        &["hevc_videotoolbox"]
    } else {
        &["hevc_nvenc", "hevc_vaapi", "hevc_qsv"]
    };
    all.iter().copied().find(|coder| {
        let mut words = words("-nostdin -loglevel error");
        let (before, behind) = card(coder, 25, Speed::Medium);
        words.extend(before);
        words.extend(self::words("-f lavfi -i testsrc2=size=640x360:rate=25 -frames:v 3 -vf"));
        words.push(card_form(coder).into());
        words.extend(behind);
        words.extend(self::words("-f null -"));
        command(ffmpeg).args(words).output().is_ok_and(|done| done.status.success())
    })
}

/// The last filter for it: ten bits, and for VAAPI into the card.
fn card_form(coder: &str) -> &'static str {
    if coder == "hevc_vaapi" {
        "format=p010,hwupload"
    } else {
        "format=p010le"
    }
}

/// What comes before the file, and how it packs.
fn card(coder: &str, crf: i32, speed: Speed) -> (Vec<String>, Vec<String>) {
    let preset = match speed {
        Speed::Medium => "p5",
        Speed::Slow => "p6",
        Speed::Slower => "p7",
    };
    match coder {
        "hevc_nvenc" => (
            Vec::new(),
            words(&format!("-c:v hevc_nvenc -preset {preset} -tune hq -rc vbr -b:v 0 -cq {crf} -spatial-aq 1 -profile:v main10")),
        ),
        "hevc_amf" => (
            Vec::new(),
            words(&format!("-c:v hevc_amf -quality quality -rc cqp -qp_i {crf} -qp_p {crf} -profile:v main10")),
        ),
        "hevc_qsv" => (Vec::new(), words(&format!("-c:v hevc_qsv -preset slow -global_quality {crf} -profile:v main10"))),
        "hevc_vaapi" => (
            words("-vaapi_device /dev/dri/renderD128"),
            words(&format!("-c:v hevc_vaapi -rc_mode CQP -qp {crf} -profile:v main10")),
        ),
        // (From 1 to 100, larger is finer.)
        other => (Vec::new(), words(&format!("-c:v {other} -q:v {} -profile:v main10", (110 - crf * 2).clamp(1, 100)))),
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

/// What is done with one file.
#[derive(Clone, Debug, Default, PartialEq)]
struct Plan {
    before: Vec<String>,
    /// Everything between the file and the new name.
    behind: Vec<String>,
    /// For the name: "_crop_q24_sdr".
    mark: String,
    ending: String,
    notes: Vec<Note>,
    /// It has to be HDR.
    hdr: bool,
    /// Its Dolby Vision is written again.
    dolby: bool,
    x265: bool,
}

/// Up to this size it stays as it is; larger ones are made smaller and keep their shape.
fn size(height: i32, video: &Stream, bars: Option<Bars>) -> Option<String> {
    let [wide, high, ..] = bars.unwrap_or([video.width, video.height, 0, 0]);
    let most = height * 16 / 9;
    // (A film with 1920 × 800 is a 1080p film; one that stands upright is measured the other way round.)
    let (most_wide, most_high) = if wide >= high { (most, height) } else { (height, most) };
    (height > 0 && (wide > most_wide || high > most_high)).then(|| {
        format!("scale=w={most_wide}:h={most_high}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos")
    })
}

/// HDR into usual colours, with the processor.
const TO_SDR: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=0,zscale=t=bt709:m=bt709:r=tv";

fn x265(wishes: &Wishes, transfer: &str) -> String {
    let mut all = vec!["log-level=error".to_string(), "aq-mode=3".into()];
    if wishes.detail {
        // What makes it look washed out: the smoothing between and behind the blocks.
        all.extend(["no-sao=1".into(), "deblock=-1,-1".into()]);
    }
    if transfer == "smpte2084" {
        all.push("hdr10-opt=1".into());
    }
    if !transfer.is_empty() {
        all.push("repeat-headers=1".into());
    }
    all.extend(wishes.extra.split(':').map(str::trim).filter(|word| !word.is_empty()).map(String::from));
    all.join(":")
}

/// `Err`: why it is left out.
fn plan(
    file: &File,
    wishes: &Wishes,
    name: &Path,
    bars: Option<Bars>,
    card_coder: Option<&str>,
) -> Result<Plan, Note> {
    let mut plan = Plan::default();
    let form = match (wishes.form, ending(name).as_str()) {
        (Form::Keep, "mp4" | "m4v" | "mov") => Form::Mp4,
        (Form::Keep, "webm") => Form::Webm,
        (Form::Keep, _) => Form::Mkv,
        (form, _) => form,
    };
    let sounds: Vec<&Stream> = file.all(Kind::Audio).collect();
    if [Form::Mp3, Form::M4a, Form::Flac].contains(&form) {
        let first = sounds.first().ok_or(Note::NoVideo)?;
        plan.ending = format!("{form:?}").to_lowercase();
        plan.behind = words(&format!("-map 0:{} -vn -map_metadata 0", first.index));
        plan.behind.extend(match form {
            Form::Mp3 => words("-c:a libmp3lame -q:a 2"),
            Form::M4a if first.codec == "aac" => words("-c:a copy"),
            Form::M4a => words("-c:a aac -b:a 192k"),
            _ => words("-c:a flac"),
        });
        return Ok(plan);
    }
    let video = file.video().ok_or(Note::NoVideo)?;
    let copy = wishes.video == Video::Copy;
    plan.ending = match (wishes.form, form) {
        (Form::Keep, Form::Mp4) => ending(name),
        (_, Form::Mp4) => "mp4".into(),
        (_, Form::Webm) => "webm".into(),
        _ => "mkv".into(),
    };
    // WebM takes only AV1 (of those that are packed here).
    let coder = if form == Form::Webm && !copy { Video::Av1 } else { wishes.video };
    let sdr = !copy
        && (video.is_hdr() || video.dolby_vision)
        && (wishes.hdr == Hdr::Sdr || (video.is_hdr() && coder == Video::X264));
    let dolby = video.keeps_dolby() && !copy && !sdr && [Video::X265, Video::Av1].contains(&coder);
    match wishes.hdr {
        Hdr::Skip if video.is_hdr() || video.dolby_vision => return Err(Note::IsHdr),
        // Its own data would be lost; and without HDR10 below them (profile 5) the colours would be wrong.
        _ if video.dolby_vision && !copy && !dolby && !(sdr && video.is_hdr()) => {
            return Err(Note::IsDolbyVision)
        }
        _ => {}
    }
    // It tells where the black bars are: without them that would be wrong.
    let bars = bars.filter(|_| !dolby);
    if dolby && wishes.bars {
        plan.notes.push(Note::BarsStay);
    }
    plan.dolby = dolby;
    plan.x265 = !copy && coder == Video::X265;
    plan.hdr = video.is_hdr() && !sdr;
    if sdr {
        plan.notes.push(Note::ToSdr);
    }
    plan.behind = words(&format!("-map 0:{}", video.index));
    if copy {
        plan.behind.extend(words("-c:v copy"));
        if video.codec == "hevc" && form == Form::Mp4 {
            plan.behind.extend(words("-tag:v hvc1"));
        }
        plan.mark = "_copy".into();
    } else {
        // Without ten bits HDR would show steps in the sky.
        let ten = coder != Video::X264 && (wishes.ten_bit || plan.hdr);
        let pixels = if ten { "format=yuv420p10le" } else { "format=yuv420p" };
        let crop = bars.map(|[wide, high, x, y]| format!("crop={wide}:{high}:{x}:{y}"));
        let last = match (coder, card_coder) {
            (Video::Card, Some(card)) => card_form(card),
            _ => pixels,
        };
        let smaller = size(wishes.height, video, bars);
        if smaller.is_some() {
            plan.mark = format!("_{}p", wishes.height);
        }
        let filters = [crop, smaller, sdr.then(|| TO_SDR.to_string()), Some(last.to_string())];
        plan.behind.extend(["-vf".into(), filters.into_iter().flatten().collect::<Vec<_>>().join(",")]);
        let preset = match wishes.speed {
            Speed::Medium => ("medium", 6),
            Speed::Slow => ("slow", 5),
            Speed::Slower => ("slower", 4),
        };
        let crf = wishes.crf;
        let transfer = if plan.hdr { video.transfer.as_str() } else { "" };
        match (coder, card_coder) {
            (Video::Card, Some(card)) => {
                let (before, behind) = self::card(card, crf, wishes.speed);
                plan.before = before;
                plan.behind.extend(behind);
                plan.behind.extend(words("-tag:v hvc1"));
                plan.mark += &format!("_cardq{crf}");
            }
            (Video::Av1, _) => {
                let detail = if wishes.detail { ":enable-tf=0" } else { "" };
                plan.behind.extend(words(&format!(
                    "-c:v libsvtav1 -crf {} -preset {} -svtav1-params tune=0{detail}",
                    wishes.crf_av1, preset.1
                )));
                if dolby {
                    plan.behind.extend(words("-dolbyvision 1"));
                }
                plan.mark += &format!("_av1q{}", wishes.crf_av1);
            }
            (Video::X264, _) => {
                let detail = if wishes.detail { ":deblock=-1,-1" } else { "" };
                plan.behind.extend(words(&format!(
                    "-c:v libx264 -crf {crf} -preset {} -x264-params aq-mode=3{detail}",
                    preset.0
                )));
                plan.mark += &format!("_x264q{crf}");
            }
            _ => {
                plan.behind
                    .extend(words(&format!("-c:v libx265 -crf {crf} -preset {} -tag:v hvc1", preset.0)));
                plan.behind.extend(["-x265-params".into(), x265(wishes, transfer)]);
                if dolby {
                    // (It has to have a limit then. So high that it is hardly ever reached.)
                    let most = if video.width > 1920 { 40 } else { 20 };
                    plan.behind.extend(words(&format!("-dolbyvision 1 -maxrate {most}M -bufsize {most}M")));
                }
                plan.mark += &format!("_q{crf}");
            }
        }
        if bars.is_some() {
            plan.mark = format!("_crop{}", plan.mark);
        }
        if sdr {
            plan.mark += "_sdr";
            plan.behind
                .extend(words("-color_primaries bt709 -color_trc bt709 -colorspace bt709 -color_range tv"));
        } else {
            for (name, value) in [
                ("-color_primaries", &video.primaries),
                ("-color_trc", &video.transfer),
                ("-colorspace", &video.matrix),
            ] {
                if !value.is_empty() {
                    plan.behind.extend([name.to_string(), value.clone()]);
                }
            }
        }
    }
    for (number, track) in sounds.iter().enumerate() {
        plan.behind.extend(words(&format!("-map 0:{}", track.index)));
        plan.behind.extend(sound::words(number, &sound::plan(track, wishes.audio, form)));
    }
    let mut number = 0;
    for track in file.all(Kind::Subtitle) {
        if form != Form::Mkv && !track.is_text() {
            if !plan.notes.contains(&Note::WithoutPictureSubtitles) {
                plan.notes.push(Note::WithoutPictureSubtitles);
            }
            continue;
        }
        let coder = match form {
            Form::Mp4 => "mov_text",
            Form::Webm => "webvtt",
            // (Matroska does not know those of MP4.)
            _ if track.codec == "mov_text" => "srt",
            _ => "copy",
        };
        plan.behind.extend(words(&format!("-map 0:{} -c:s:{number} {coder}", track.index)));
        number += 1;
    }
    if form == Form::Mkv {
        // Fonts for the subtitles.
        plan.behind.extend(words("-map 0:t? -c:t copy"));
    }
    plan.behind.extend(words("-map_metadata 0 -map_chapters 0"));
    if form == Form::Mp4 {
        plan.behind.extend(words("-movflags +faststart"));
        if dolby || (copy && video.dolby_vision) {
            // Else MP4 would not tell that it is Dolby Vision.
            plan.behind.extend(words("-strict unofficial"));
        }
    }
    Ok(plan)
}

/// What came out of a file.
#[derive(Debug)]
pub struct Made {
    pub path: PathBuf,
    pub notes: Vec<Note>,
    pub before: u64,
    pub after: u64,
}

#[derive(Debug)]
pub enum Outcome {
    Made(Made),
    LeftOut(Note),
}

/// This ffmpeg can write Dolby Vision (since 7.1).
fn writes_dolby(tools: &Tools, coder: &str) -> bool {
    let told = command(&tools.ffmpeg).args(["-hide_banner", "-h", &format!("encoder={coder}")]).output();
    told.is_ok_and(|told| String::from_utf8_lossy(&told.stdout).contains("dolbyvision"))
}

/// Such a file has all that makes it HDR.
fn still_hdr(tools: &Tools, before: &File, path: &Path, new: &Path, dolby: bool) -> bool {
    let (Some(old), Ok(file)) = (before.video(), look(&tools.ffprobe, new)) else { return false };
    let Some(video) = file.video() else { return false };
    if before.video().is_some_and(|old| old.keeps_dolby() && dolby) && !video.dolby_vision {
        return false;
    }
    let same = video.ten_bit() && video.transfer == old.transfer && video.primaries == old.primaries;
    let (had, has) = (light(&tools.ffprobe, path), light(&tools.ffprobe, new));
    same && had.iter().all(|one| has.contains(one))
}

pub struct How<'a> {
    pub tools: &'a Tools,
    pub wishes: &'a Wishes,
    /// See `find_card`.
    pub card: Option<&'a str>,
    /// Not 0: only so many seconds from the middle.
    pub trial: u32,
    pub otherwise: &'a Path,
    pub signals: &'a Signals,
    pub held: &'a dyn Fn(bool),
}

pub fn convert(how: &How, job: &Job, report: &mut dyn FnMut(f64, Now)) -> Result<Outcome, Broken> {
    let (path, tools, wishes) = (Path::new(&job.path), how.tools, how.wishes);
    let mut file = look(&tools.ffprobe, path)?;
    for video in file.streams.iter_mut().filter(|one| one.keeps_dolby()) {
        let coder =
            if wishes.video == Video::Av1 || wishes.form == Form::Webm { "libsvtav1" } else { "libx265" };
        if !writes_dolby(tools, coder) {
            video.dolby_kind = None;
        }
    }
    let file = file;
    if wishes.video == Video::Card && how.card.is_none() {
        return Err(Broken::Failed("no graphics card that packs HEVC with 10 bits".into()));
    }
    let bars = match file.video().filter(|_| wishes.bars && wishes.video != Video::Copy) {
        Some(video) => find_bars(tools, path, video, file.seconds),
        None => None,
    };
    let plan = match plan(&file, wishes, path, bars, how.card) {
        Ok(plan) => plan,
        Err(note) => return Ok(Outcome::LeftOut(note)),
    };
    let mut parts = job.parts.clone();
    if how.trial > 0 {
        let long = f64::from(how.trial).min(file.seconds);
        let from = (file.seconds - long) / 2.0;
        parts = vec![Span { from, to: from + long }];
    }
    let mark = if parts.is_empty() || how.trial > 0 { "" } else { "_part" };
    let name = format!("{}{mark}{}{DONE}.{}", stem(path), plan.mark, plan.ending);
    let place = if how.trial > 0 { std::env::temp_dir() } else { folder(path, how.otherwise) };
    let target = place.join(name);
    if target.exists() {
        if how.trial == 0 {
            return Ok(Outcome::LeftOut(Note::ThereAlready));
        }
        let _ = std::fs::remove_file(&target);
    }
    let mut between = Between::default();
    let new = between.add(unfinished(&target));
    let mut notes = plan.notes.clone();
    // HDR10+: x265 gets it from files, one for each part.
    let mut film = None;
    if let Some(video) = file.video().filter(|one| plan.hdr && plus::is_in(&tools.ffprobe, path, one)) {
        if plan.x265 && video.codec == "hevc" {
            film = Some((Film::read(tools, path, video, &place, how.signals)?, video));
        } else if wishes.video != Video::Copy {
            notes.push(Note::HdrPlusLost);
        }
    }
    let mut wanted = Vec::new();
    let total =
        if parts.is_empty() { file.seconds } else { parts.iter().map(|part| part.to - part.from).sum() };
    let frame = 1.0 / file.video().map_or(25.0, |video| video.fps);
    let mut scenes =
        |part: Option<&Span>, number: usize, between: &mut Between| -> Result<Option<String>, Broken> {
            let Some((film, _)) = &film else { return Ok(None) };
            let span = part.map(|part| span_times(path, &file, part.from, part.to - part.from, frame));
            let Some(all) = film.part(span) else { return Ok(None) };
            let name = format!(".exomotion-{}-{number}.json", std::process::id());
            std::fs::write(between.add(place.join(&name)), plus::json(&all))
                .map_err(|err| err.to_string())?;
            wanted.extend(all);
            Ok(Some(name))
        };
    let all_words = |part: Option<&Span>, target: &Path, scenes: Option<String>| {
        let mut all = plan.before.clone();
        let (before, behind) = part
            .map(|part| span_words(path, &file, part.from, part.to - part.from, frame))
            .unwrap_or_default();
        all.extend(before);
        all.extend(["-i".into(), job.path.clone()]);
        all.extend(behind);
        for word in &plan.behind {
            let own = scenes.as_ref().filter(|_| all.last().is_some_and(|last| last == "-x265-params"));
            all.push(own.map_or(word.clone(), |scenes| format!("{word}:dhdr10-info={scenes}")));
        }
        all.push(target.to_string_lossy().into_owned());
        all
    };
    let mut step = |words: &[String], done: f64| {
        let mut tell = |now: Now| report(((done + now.seconds) / total.max(0.1)).min(1.0), now);
        run_in(Some(&place), &tools.ffmpeg, words, how.signals, &mut tell, how.held)
    };
    match parts.as_slice() {
        [] => step(&all_words(None, &new, scenes(None, 0, &mut between)?), 0.0)?,
        [one] => step(&all_words(Some(one), &new, scenes(Some(one), 0, &mut between)?), 0.0)?,
        several => {
            let (mut done, mut pieces) = (0.0, Vec::new());
            for (number, part) in several.iter().enumerate() {
                let piece = place.join(format!(".exomotion-{}-{number}.{}", std::process::id(), plan.ending));
                let scenes = scenes(Some(part), number, &mut between)?;
                step(&all_words(Some(part), &between.add(piece.clone()), scenes), done)?;
                done += part.to - part.from;
                pieces.push((piece, None));
            }
            let names = between.add(place.join(format!(".exomotion-{}.txt", std::process::id())));
            std::fs::write(&names, list(&pieces)).map_err(|err| err.to_string())?;
            let mut words = words("-f concat -safe 0 -i");
            words.push(names.to_string_lossy().into_owned());
            words.extend(self::words("-map 0 -c copy"));
            words.push(new.to_string_lossy().into_owned());
            step(&words, 0.0)?;
        }
    }
    // A file that ends too early would look like a good one.
    let there = look(&tools.ffprobe, &new)?;
    if (there.seconds - total).abs() > 2.0 {
        return Err(Broken::Failed(format!("{:.1} s instead of {total:.1} s", there.seconds)));
    }
    // Picture by picture the same?
    if let Some((_, video)) = film {
        let there = Film::read(tools, &new, there.video().unwrap_or(video), &place, how.signals)?.part(None);
        if there.as_ref() != Some(&wanted) {
            notes.push(Note::HdrPlusLost);
        }
    }
    if plan.hdr && !still_hdr(tools, &file, path, &new, plan.dolby) {
        notes.push(Note::HdrLost);
    }
    std::fs::rename(&new, &target).map_err(|err| format!("{}: {err}", target.display()))?;
    let after = if how.trial > 0 && total > 0.0 {
        (there.bytes as f64 / total * file.seconds) as u64
    } else {
        there.bytes
    };
    // Only these parts of the old file count.
    let share = if parts.is_empty() || how.trial > 0 { 1.0 } else { total / file.seconds.max(0.1) };
    let before = (file.bytes as f64 * share.min(1.0)) as u64;
    Ok(Outcome::Made(Made { path: target, notes, before, after }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(form: &str, transfer: &str) -> File {
        let video = Stream {
            kind: Kind::Video,
            codec: "h264".into(),
            width: 3840,
            height: 1600,
            form: form.into(),
            transfer: transfer.into(),
            primaries: if transfer.is_empty() { "" } else { "bt2020" }.into(),
            fps: 24.0,
            ..Stream::default()
        };
        let one = |index, kind, codec: &str, channels| Stream {
            index,
            kind,
            codec: codec.into(),
            channels,
            ..Stream::default()
        };
        let streams = vec![
            video,
            one(1, Kind::Audio, "truehd", 8),
            one(2, Kind::Subtitle, "subrip", 0),
            one(3, Kind::Subtitle, "hdmv_pgs_subtitle", 0),
        ];
        File { seconds: 100.0, start: 0.0, bytes: 1000, streams }
    }

    fn text(plan: &Plan) -> String {
        plan.behind.join(" ")
    }

    #[test]
    fn the_usual_way_is_that_of_the_script() {
        let name = Path::new("/a/film.avi");
        let usual = plan(&film("yuv420p", ""), &Wishes::default(), name, None, None).unwrap();
        let all = text(&usual);
        assert!(all.contains("-vf format=yuv420p10le -c:v libx265 -crf 24 -preset medium"), "{all}");
        assert!(all.contains("aq-mode=3") && !all.contains("no-sao") && !all.contains("hdr10"), "{all}");
        assert!(
            all.contains("-map 0:1 -c:a:0 aac -b:a:0 384k") && all.contains("-map 0:3 -c:s:1 copy"),
            "{all}"
        );
        assert_eq!((usual.mark.as_str(), usual.ending.as_str(), usual.hdr), ("_q24", "mkv", false));
    }

    #[test]
    fn hdr_stays_hdr() {
        let hdr = film("yuv420p10le", "smpte2084");
        let name = Path::new("/a/film.mkv");
        let wishes =
            Wishes { ten_bit: false, detail: true, extra: "psy-rd=2.5: ".into(), ..Wishes::default() };
        let kept = plan(&hdr, &wishes, name, None, None).unwrap();
        let all = text(&kept);
        // (Always with ten bits.)
        assert!(
            kept.hdr && all.contains("format=yuv420p10le") && all.contains("-color_trc smpte2084"),
            "{all}"
        );
        assert!(all.contains("no-sao=1:deblock=-1,-1:hdr10-opt=1:repeat-headers=1:psy-rd=2.5"), "{all}");
        // H.264 cannot have it here: usual colours instead of washed out ones.
        let wishes = Wishes { video: Video::X264, ..Wishes::default() };
        let all = plan(&hdr, &wishes, name, None, None).unwrap();
        assert!(
            all.notes == [Note::ToSdr] && all.mark == "_x264q24_sdr" && text(&all).contains("tonemap=mobius")
        );
        assert!(text(&all).contains("-color_trc bt709") && !text(&all).contains("smpte2084"));
        let skip = Wishes { hdr: Hdr::Skip, ..Wishes::default() };
        assert_eq!(plan(&hdr, &skip, name, None, None), Err(Note::IsHdr));
        let mut dolby = hdr;
        dolby.streams[0].dolby_vision = true;
        assert_eq!(plan(&dolby, &Wishes::default(), name, None, None), Err(Note::IsDolbyVision));
        let sdr = Wishes { hdr: Hdr::Sdr, ..Wishes::default() };
        assert!(plan(&dolby, &sdr, name, None, None).is_ok());
        dolby.streams[0].transfer = String::new();
        assert_eq!(plan(&dolby, &sdr, name, None, None), Err(Note::IsDolbyVision));
    }

    #[test]
    fn smaller_and_without_bars() {
        let wishes = Wishes { height: 1080, form: Form::Mp4, ..Wishes::default() };
        let bars = Some([3840, 1500, 0, 50]);
        let all = plan(&film("yuv420p", ""), &wishes, Path::new("/a/film.mkv"), bars, None).unwrap();
        assert!(text(&all).contains("-vf crop=3840:1500:0:50,scale=w=1920:h=1080:"), "{}", text(&all));
        assert!(text(&all).contains("-c:s:0 mov_text") && !text(&all).contains("0:3"));
        assert_eq!(
            (all.mark.as_str(), all.notes.as_slice()),
            ("_crop_1080p_q24", &[Note::WithoutPictureSubtitles][..])
        );
        // (What is small enough stays.)
        let small = Stream { width: 1920, height: 800, ..Stream::default() };
        assert_eq!(size(1080, &small, None), None);
        assert!(size(720, &small, None).unwrap().contains("w=1280:h=720"));
        let upright = Stream { width: 1080, height: 1920, ..Stream::default() };
        assert!(
            size(1080, &upright, None).is_none()
                && size(720, &upright, None).unwrap().contains("w=720:h=1280")
        );
        let bars = [[1920, 800, 0, 140], [1920, 804, 0, 138], [0, 0, 0, 0], [-1904, -1072, 1914, 1078]];
        assert_eq!(without_bars(&bars, 1920, 1080), Some([1920, 804, 0, 138]));
        assert_eq!(without_bars(&[[1920, 1076, 0, 2]], 1920, 1080), None);
        assert_eq!(without_bars(&[], 1920, 1080), None);
    }

    #[test]
    fn other_forms() {
        let film = film("yuv420p", "");
        let name = Path::new("/a/film.MOV");
        let with = |wishes: Wishes| plan(&film, &wishes, name, None, Some("hevc_vaapi")).unwrap();
        let webm = with(Wishes { form: Form::Webm, ..Wishes::default() });
        assert!(text(&webm).contains("-c:v libsvtav1 -crf 30 -preset 6") && text(&webm).contains("libopus"));
        let keep = with(Wishes { form: Form::Keep, video: Video::Copy, ..Wishes::default() });
        assert_eq!((keep.ending.as_str(), keep.mark.as_str()), ("mov", "_copy"));
        let card = with(Wishes { video: Video::Card, ..Wishes::default() });
        assert!(
            card.before.join(" ").contains("-vaapi_device")
                && text(&card).contains("hwupload -c:v hevc_vaapi")
        );
        let sound = with(Wishes { form: Form::Flac, ..Wishes::default() });
        assert_eq!((sound.ending.as_str(), text(&sound).contains("-c:a flac")), ("flac", true));
    }

    #[test]
    fn a_folder() {
        let folder = std::env::temp_dir().join(format!("exomotion-videos-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("b")).unwrap();
        for name in
            ["e10.mkv", "e2.MKV", "e2_q24.done.mkv", "e3.part.mkv", "text.txt", "b/x.mp4", ".hidden.mkv"]
        {
            std::fs::write(folder.join(name), b"").unwrap();
        }
        let names = |below| {
            let all = videos(&folder, below);
            all.iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(false), ["e2.MKV", "e10.mkv"]);
        assert_eq!(names(true), ["x.mp4", "e2.MKV", "e10.mkv"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
