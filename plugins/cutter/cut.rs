//! Cuts parts out of a file. Usually nothing is packed again: a part then begins at the key picture before it. "Exactly" means that only
//! the pictures from the beginning to the next key picture, and those behind the last one, are packed again; everything between is copied.
use crate::names::{ending, folder, free, list, stem, unfinished, Between};
use crate::probe::{look, File, Kind, Stream};
use crate::run::{command, run, Broken, Now, Signals};
use crate::talk_cutter::{Cut, Note, Span};
use std::path::{Path, PathBuf};

pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

/// A packed picture. The times are those of the player: the file begins at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packet {
    /// When it is shown.
    pts: f64,
    /// When it is unpacked. `None`: the file does not tell.
    dts: Option<f64>,
    key: bool,
}

/// A piece of the picture track.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    /// From, to.
    Packed(f64, f64),
    /// From this key picture; up to here by the time of unpacking (`None`: to the end of the file); so long it is seen.
    Copied(f64, Option<f64>, f64),
}

#[derive(Clone, Debug, PartialEq)]
enum Plan {
    /// Begins at this key picture.
    Fast(f64),
    Joined(Vec<Piece>),
    /// Everything is packed again.
    Whole,
}

fn told(line: &str, start: f64) -> Option<Packet> {
    let mut fields = line.trim().split(',');
    let mut time = || fields.next().map(|text| text.parse::<f64>().ok().map(|time| time - start));
    let (pts, dts) = (time()?, time()?);
    let key = fields.next()?.starts_with('K');
    Some(Packet { pts: pts.or(dts)?, dts, key })
}

/// From the key picture before this time on, for so many seconds; in the order of the file.
fn packets(tools: &Tools, path: &Path, file: &File, from: f64, seconds: f64) -> Vec<Packet> {
    let Some(video) = file.video() else { return Vec::new() };
    // (From the beginning without a time: looking for it could skip the very first picture.)
    let at = if from > 0.0 { format!("{:.6}", (from + file.start).max(0.0)) } else { String::new() };
    let done = command(&tools.ffprobe)
        .args(["-v", "error", "-select_streams", &video.index.to_string()])
        .args(["-read_intervals", &format!("{at}%+{seconds:.3}")])
        .args(["-show_entries", "packet=pts_time,dts_time,flags", "-of", "csv=p=0", "-i"])
        .arg(path)
        .output();
    let text = done.map(|done| String::from_utf8_lossy(&done.stdout).into_owned()).unwrap_or_default();
    text.lines().filter_map(|line| told(line, file.start)).collect()
}

/// The same, but certainly with a key picture at or before this time: not every form knows where to look for one.
fn packets_with_key(tools: &Tools, path: &Path, file: &File, from: f64, seconds: f64) -> Vec<Packet> {
    let mut all = Vec::new();
    for back in [0.0, 5.0, 30.0, from] {
        let begin = (from - back).max(0.0);
        all = packets(tools, path, file, begin, seconds + from - begin);
        if all.iter().any(|packet| packet.key && packet.pts <= from + 0.01) {
            break;
        }
    }
    all
}

/// The key picture where a part that shall begin here begins without packing again.
fn key_before(packets: &[Packet], from: f64, frame: f64) -> f64 {
    let keys = packets.iter().filter(|packet| packet.key && packet.pts <= from + frame / 2.0);
    keys.map(|packet| packet.pts)
        .fold(None, |last: Option<f64>, pts| Some(last.map_or(pts, |last| last.max(pts))))
        .unwrap_or(from)
}

/// The first picture at this time or after it. (Few pictures begin at a round time: what lies between two of them would be rounded.)
fn picture_at(packets: &[Packet], at: f64) -> f64 {
    let all = packets.iter().map(|packet| packet.pts).filter(|pts| *pts > at - 0.002);
    all.min_by(f64::total_cmp).unwrap_or(at)
}

/// How far to look for a key picture. (Films have one every 10 seconds at the latest, some recordings seldom.)
const FAR: f64 = 30.0;

pub fn begins(tools: &Tools, path: &Path, parts: &[Span]) -> Result<Vec<f64>, String> {
    let file = look(&tools.ffprobe, path)?;
    let Some(video) = file.video() else { return Ok(parts.iter().map(|part| part.from).collect()) };
    let frame = 1.0 / video.fps;
    Ok(parts
        .iter()
        .map(|part| {
            key_before(&packets_with_key(tools, path, &file, part.from, 0.5), part.from, frame).max(0.0)
        })
        .collect())
}

/// Only these can be joined with pieces that x264 and x265 have packed.
fn can_join(video: &Stream) -> bool {
    let forms = ["yuv420p", "yuvj420p", "yuv420p10le"];
    let h264 = video.codec == "h264" && video.form != "yuv420p10le";
    (h264 || video.codec == "hevc")
        && forms.contains(&video.form.as_str())
        && !video.interlaced
        && !video.dolby_vision
}

/// `first`: the pictures from the key picture before the beginning on; `last`: from the last key picture before the end on.
fn pieces(first: &[Packet], last: &[Packet], part: Span, frame: f64) -> Option<Vec<Piece>> {
    let near = frame / 2.0;
    let next = |from: f64| {
        first.iter().filter(|one| one.key && one.pts > from - near).map(|one| one.pts).min_by(f64::total_cmp)
    };
    let begin = next(part.from)?;
    let end = last
        .iter()
        .filter(|one| one.key && one.pts < part.to + near)
        .map(|one| one.pts)
        .max_by(f64::total_cmp)?;
    if begin >= end - near {
        // Less than one whole piece between them: there is nothing to copy.
        return Some(vec![Piece::Packed(part.from, part.to)]);
    }
    let at = last.iter().position(|one| one.key && one.pts == end)?;
    // Pictures behind this key picture may be shown before it: they need it, so they are packed again, too.
    let seen =
        last[at..].iter().map(|one| one.pts).filter(|pts| *pts > end - 1.0).min_by(f64::total_cmp)?.min(end);
    let until = last[at].dts?;
    let mut all = Vec::new();
    if begin > part.from + near {
        all.push(Piece::Packed(part.from, begin));
    }
    all.push(Piece::Copied(begin, Some(until), seen - begin));
    if part.to > seen + near {
        all.push(Piece::Packed(seen, part.to));
    }
    Some(all)
}

/// The part becomes one of whole pictures.
fn plan(tools: &Tools, path: &Path, file: &File, part: &mut Span, exact: bool) -> (Plan, Option<Note>) {
    let Some(video) = file.video() else { return (Plan::Fast(part.from), None) };
    let frame = 1.0 / video.fps;
    let first = packets_with_key(tools, path, file, part.from, if exact { FAR } else { 0.5 });
    let key = key_before(&first, part.from, frame).max(0.0);
    if !exact {
        return (Plan::Fast(key), None);
    }
    if video.dolby_vision {
        // (Its extra data would be lost.)
        return (Plan::Fast(key), Some(Note::NotExact));
    }
    let near_end = packets_with_key(tools, path, file, part.to, 2.0);
    *part = Span { from: picture_at(&first, part.from), to: picture_at(&near_end, part.to) };
    if can_join(video) {
        let mut last = near_end;
        // Matroska only knows the time of unpacking of what comes a little later than the place where the reading began.
        let end = key_before(&last, part.to, frame);
        if last.iter().any(|one| one.key && one.pts == end && one.dts.is_none()) {
            last = packets_with_key(tools, path, file, (end - 0.5).max(0.0), part.to - end + 2.5);
        }
        if let Some(pieces) = pieces(&first, &last, *part, frame) {
            return (Plan::Joined(pieces), None);
        }
    }
    (Plan::Whole, Some(Note::PackedAgain))
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

fn input(path: &Path) -> [String; 2] {
    ["-i".into(), path.to_string_lossy().into_owned()]
}

/// So much behind a key picture the seeking aims: ffmpeg looks for one a little before the time that it is told.
const BEHIND: f64 = 0.2;

/// Forms for broadcasting: they do not tell where their key pictures are.
fn without_list(path: &Path) -> bool {
    ["ts", "m2ts", "mts", "mpg", "mpeg", "vob"].contains(&ending(path).as_str())
}

/// Longer than the way from one key picture to the next in such files.
const EARLIER: f64 = 15.0;

/// The words before and behind the file for a part that is packed again: from the picture at `from` on, `frame`: as long as one is seen.
/// Without a list of key pictures ffmpeg would begin at the next one and leave out what lies before it: so it begins to unpack much
/// earlier, and throws away what is not wanted.
pub fn span_words(
    path: &Path,
    file: &File,
    from: f64,
    seconds: f64,
    frame: f64,
) -> (Vec<String>, Vec<String>) {
    if !without_list(path) {
        // (A quarter of a picture earlier: rounding does not lose the first one.)
        let (from, seconds) = ((from - frame / 4.0).max(0.0), seconds - frame / 4.0);
        return (words(&format!("-ss {from:.6} -t {seconds:.6}")), Vec::new());
    }
    // The times as they stand in the file: else ffmpeg counts from the first of those tracks that it uses, and that is not always the
    // same one.
    let mut before = words("-copyts");
    if from > EARLIER {
        before.extend(words(&format!("-ss {:.6}", from - EARLIER)));
    }
    let begin = (from + file.start - frame / 2.0).max(0.0);
    // (Measured: it takes the end half a picture too early. Between a quarter and a whole picture more is right.)
    (before, words(&format!("-ss {begin:.6} -t {:.6}", seconds + frame / 2.0)))
}

/// Which pictures `span_words` takes: from, until, in seconds as they stand in the file.
pub fn span_times(path: &Path, file: &File, from: f64, seconds: f64, frame: f64) -> (f64, f64) {
    let begin = from + file.start;
    if without_list(path) {
        (begin - frame / 2.0, begin + seconds)
    } else {
        (begin - frame / 4.0, begin + seconds - frame / 2.0)
    }
}

/// Where ffmpeg is told to begin, so that the first picture is this key picture. Forms for broadcasting have no list of them: there it
/// goes somewhere near the time and takes the next key picture, so it has to begin a little before.
fn aim(path: &Path, key: f64) -> f64 {
    if without_list(path) {
        (key - 0.05).max(0.0)
    } else {
        key + BEHIND
    }
}

/// Packs like the file is packed, so finely that nobody sees it.
fn packer(video: &Stream) -> Vec<String> {
    let mut all = if video.codec == "hevc" {
        let light = if video.transfer == "smpte2084" { ":hdr10-opt=1" } else { "" };
        words(&format!("-c:v libx265 -crf 16 -preset medium -x265-params log-level=error:open-gop=0:repeat-headers=1{light}"))
    } else {
        words("-c:v libx264 -crf 15 -preset medium")
    };
    let form = if video.ten_bit() { "yuv420p10le" } else { "yuv420p" };
    all.extend(["-pix_fmt".into(), form.into()]);
    for (name, value) in [
        ("-color_trc", &video.transfer),
        ("-color_primaries", &video.primaries),
        ("-colorspace", &video.matrix),
    ] {
        if !value.is_empty() {
            all.extend([name.to_string(), value.clone()]);
        }
    }
    all
}

/// One piece of the picture alone, in a form that can be joined.
fn piece_words(path: &Path, file: &File, video: &Stream, piece: Piece, target: &Path) -> Vec<String> {
    let frame = 1.0 / video.fps;
    let mut all;
    match piece {
        Piece::Packed(from, to) => {
            // (A quarter of a picture earlier: rounding does not lose the first one.)
            let (before, behind) = span_words(path, file, from, to - from, frame);
            all = before;
            all.extend(input(path));
            all.extend(behind);
            all.extend(words(&format!("-map 0:{} -fps_mode passthrough", video.index)));
            all.extend(packer(video));
        }
        Piece::Copied(from, until, _) => {
            let (at, own) = (aim(path, from), without_list(path));
            // (With the times of the file, as above: then the end is one of them, too.)
            all = words(if own { "-copyts" } else { "" });
            all.extend(words(&format!("-ss {at:.6}")));
            all.extend(input(path));
            all.extend(words(&format!("-map 0:{} -c:v copy", video.index)));
            if let Some(until) = until {
                let end = until - frame / 2.0;
                all.extend(words(&if own {
                    format!("-to {:.6}", end + file.start)
                } else {
                    format!("-t {:.6}", end - at)
                }));
            }
        }
    }
    all.extend(words("-an -sn -dn -map_metadata -1 -map_chapters -1 -muxdelay 0 -muxpreload 0 -f mpegts"));
    all.push(target.to_string_lossy().into_owned());
    all
}

/// Everything but the picture, or only the tracks that this form takes.
fn others(file: &File, number: usize, with_attachments: bool) -> Vec<String> {
    let mut all = Vec::new();
    for stream in &file.streams {
        if [Kind::Audio, Kind::Subtitle].contains(&stream.kind)
            || (with_attachments && stream.kind == Kind::Attachment)
        {
            all.extend(["-map".into(), format!("{number}:{}", stream.index)]);
        }
    }
    all
}

/// A part as it is, from this key picture on.
fn fast_words(path: &Path, file: &File, key: f64, to: f64, target: &Path) -> Vec<String> {
    let at = if file.video().is_some() { aim(path, key) } else { key };
    let mut all = words(&format!("-ss {at:.6} -t {:.6}", to - at));
    all.extend(input(path));
    if let Some(video) = file.video() {
        all.extend(["-map".into(), format!("0:{}", video.index)]);
    }
    all.extend(others(file, 0, ending(target) == "mkv"));
    all.extend(words("-c copy -avoid_negative_ts make_zero"));
    all.extend(finish_words(target));
    all
}

fn finish_words(target: &Path) -> Vec<String> {
    let mut all = Vec::new();
    if ["mp4", "m4v", "mov"].contains(&ending(target).as_str()) {
        // (Its table of contents comes first: then it also begins at once on the web.)
        all.extend(words("-movflags +faststart"));
    }
    all.push(target.to_string_lossy().into_owned());
    all
}

/// The same form as the file, where that can take everything back; else Matroska.
fn ending_for(path: &Path) -> String {
    let now = ending(path);
    let good = ["mkv", "mp4", "m4v", "mov", "webm", "mp3", "m4a", "flac", "ogg", "opus", "wav", "mka"];
    if good.contains(&now.as_str()) {
        now
    } else {
        "mkv".into()
    }
}

/// What is heard about the work: how much of all is done, from 0 to 1, and how quick it is.
pub type Report<'a> = &'a mut dyn FnMut(f64, Now);

struct Work<'a> {
    tools: &'a Tools,
    signals: &'a Signals,
    report: Report<'a>,
    held: &'a dyn Fn(bool),
    /// Seconds of all steps, and of those that are done.
    all: f64,
    done: f64,
}

impl Work<'_> {
    fn step(&mut self, words: &[String], seconds: f64) -> Result<(), Broken> {
        let (all, done) = (self.all.max(0.1), self.done);
        let report = &mut self.report;
        let mut tell = |now: Now| report(((done + now.seconds.min(seconds)) / all).min(1.0), now);
        run(&self.tools.ffmpeg, words, self.signals, &mut tell, self.held)?;
        self.done += seconds;
        Ok(())
    }
}

/// So much the length may differ: sounds are packed in blocks, and pictures are not all equally long.
const NEAR: f64 = 1.5;

fn check(tools: &Tools, file: &Path, seconds: f64) -> Result<(), Broken> {
    let there = look(&tools.ffprobe, file)?.seconds;
    if (there - seconds).abs() > NEAR.max(seconds * 0.002) {
        return Err(Broken::Failed(format!("{there:.1} s instead of {seconds:.1} s")));
    }
    Ok(())
}

/// Several files one after the other.
fn join_words(list: &Path, target: &Path) -> Vec<String> {
    let mut all = words("-f concat -safe 0 -i");
    all.push(list.to_string_lossy().into_owned());
    all.extend(words("-map 0 -c copy"));
    all.extend(finish_words(target));
    all
}

fn write_list(path: &Path, parts: &[(PathBuf, Option<f64>)]) -> Result<(), Broken> {
    std::fs::write(path, list(parts)).map_err(|err| Broken::Failed(format!("{}: {err}", path.display())))
}

/// The new files, and what is special with them.
pub fn cut(
    tools: &Tools,
    order: &Cut,
    signals: &Signals,
    report: Report,
    held: &dyn Fn(bool),
) -> Result<(Vec<PathBuf>, Vec<Note>), Broken> {
    let path = Path::new(&order.path);
    let file = look(&tools.ffprobe, path)?;
    let mut parts: Vec<Span> = order
        .parts
        .iter()
        .map(|part| Span { from: part.from.max(0.0), to: part.to.min(file.seconds) })
        .collect();
    if parts.is_empty() || parts.iter().any(|part| part.to - part.from < 0.05) {
        return Err(Broken::Failed("a part is empty".into()));
    }
    let (folder, stem, mut ending) =
        (folder(path, Path::new(&order.otherwise)), stem(path), ending_for(path));
    let mut notes = Vec::new();
    let mut plans = Vec::new();
    for part in &mut parts {
        let (plan, note) = plan(tools, path, &file, part, order.exact);
        notes.extend(note.filter(|note| !notes.contains(note)));
        plans.push(plan);
    }
    // Parts that are packed again differ from those that are copied: in one file all have to be made in the same way.
    if order.together && plans.contains(&Plan::Whole) {
        plans.iter_mut().for_each(|plan| *plan = Plan::Whole);
    }
    if plans.contains(&Plan::Whole) && ending == "webm" {
        // (It is packed as H.264, which WebM does not take.)
        ending = "mkv".into();
    }
    let length = |plan: &Plan, part: &Span| match plan {
        Plan::Fast(key) => part.to - key,
        _ => part.to - part.from,
    };
    let total: f64 = plans.iter().zip(&parts).map(|(plan, part)| length(plan, part)).sum();
    // (Every part is written, and written once more when it is joined.)
    let mut work = Work { tools, signals, report, held, all: total * 2.0, done: 0.0 };
    let mut between = Between::default();
    let near = |name: String| folder.join(format!(".exomotion-{}-{name}", std::process::id()));
    let mut made = Vec::new();
    let mut whole: Vec<(PathBuf, Option<f64>)> = Vec::new();
    // Together: the pictures of all parts make one track, so that every piece is joined only once.
    let mut pictures: Vec<(PathBuf, Option<f64>)> = Vec::new();
    for (number, (plan, part)) in plans.iter().zip(&parts).enumerate() {
        let target = if order.together {
            between.add(near(format!("{number}.{ending}")))
        } else {
            between.add(unfinished(&free(&folder, &stem, &order.word, &ending)))
        };
        let seconds = length(plan, part);
        match plan {
            Plan::Fast(key) => work.step(&fast_words(path, &file, *key, part.to, &target), seconds)?,
            Plan::Whole => work.step(&whole_words(path, &file, *part, &target), seconds)?,
            Plan::Joined(pieces) => {
                let video = file.video().cloned().unwrap_or_default();
                for (at, piece) in pieces.iter().enumerate() {
                    let picture = between.add(near(format!("{number}-{at}.ts")));
                    let seconds = match piece {
                        Piece::Packed(from, to) => to - from,
                        Piece::Copied(_, _, seconds) => *seconds,
                    };
                    work.step(&piece_words(path, &file, &video, *piece, &picture), seconds)?;
                    pictures.push((picture, Some(seconds)));
                }
                let all = between.add(near(format!("{number}.txt")));
                if order.together {
                    // Only the sound and the subtitles of this part; the pictures come at last.
                    if file.streams.iter().any(|one| [Kind::Audio, Kind::Subtitle].contains(&one.kind)) {
                        work.step(&sound_words(path, &file, *part, &target), 0.0)?;
                        whole.push((target, Some(seconds)));
                    }
                    continue;
                }
                write_list(&all, &std::mem::take(&mut pictures))?;
                work.step(&with_sound_words(&all, path, &file, *part, &target), seconds)?;
            }
        }
        if order.together {
            whole.push((target, None));
        } else {
            check(tools, &target, seconds)?;
            made.push(finished(&target, &free(&folder, &stem, &order.word, &ending))?);
        }
    }
    if order.together {
        let target = between.add(unfinished(&free(&folder, &stem, &order.word, &ending)));
        let all = between.add(near("all.txt".into()));
        write_list(&all, &whole)?;
        if pictures.is_empty() {
            work.step(&join_words(&all, &target), total)?;
        } else {
            let seen = between.add(near("pictures.txt".into()));
            write_list(&seen, &pictures)?;
            let mut words = words("-f concat -safe 0");
            words.extend(input(&seen));
            if !whole.is_empty() {
                words.extend(self::words("-f concat -safe 0"));
                words.extend(input(&all));
            }
            words.extend(self::words("-map 0:v"));
            if !whole.is_empty() {
                words.extend(self::words("-map 1"));
            }
            words.extend(self::words("-c copy"));
            words.extend(finish_words(&target));
            work.step(&words, total)?;
        }
        check(tools, &target, total)?;
        made.push(finished(&target, &free(&folder, &stem, &order.word, &ending))?);
    }
    Ok((made, notes))
}

/// Only now it gets its name.
fn finished(from: &Path, to: &Path) -> Result<PathBuf, Broken> {
    std::fs::rename(from, to).map_err(|err| Broken::Failed(format!("{}: {err}", to.display())))?;
    Ok(to.to_path_buf())
}

/// Sound and subtitles of a part, as they are.
fn sound_words(path: &Path, file: &File, part: Span, target: &Path) -> Vec<String> {
    let mut all = words(&format!("-ss {:.6} -t {:.6}", part.from, part.to - part.from));
    all.extend(input(path));
    all.extend(others(file, 0, false));
    // (What lies between the key picture before and the beginning is left out.)
    all.extend(words("-c copy -copypriorss 0"));
    all.push(target.to_string_lossy().into_owned());
    all
}

/// The joined pictures with sound and subtitles of the file.
fn with_sound_words(pictures: &Path, path: &Path, file: &File, part: Span, target: &Path) -> Vec<String> {
    let mut all = words("-f concat -safe 0");
    all.extend(input(pictures));
    all.extend(words(&format!("-ss {:.6} -t {:.6}", part.from, part.to - part.from)));
    all.extend(input(path));
    all.extend(words("-map 0:v"));
    all.extend(others(file, 1, ending(target) == "mkv"));
    all.extend(words("-map_metadata 1 -map_chapters 1 -c copy -copypriorss 0"));
    all.extend(finish_words(target));
    all
}

/// The picture is packed again, the rest stays as it is.
fn whole_words(path: &Path, file: &File, part: Span, target: &Path) -> Vec<String> {
    let video = file.video().cloned().unwrap_or_default();
    let frame = 1.0 / video.fps;
    let (mut all, behind) = span_words(path, file, part.from, part.to - part.from, frame);
    all.extend(input(path));
    all.extend(behind);
    all.extend(["-map".into(), format!("0:{}", video.index)]);
    all.extend(others(file, 0, ending(target) == "mkv"));
    // (Every picture at its own time: none is left out or doubled by rounding.)
    all.extend(words("-c copy -copypriorss 0 -fps_mode passthrough"));
    let as_hevc =
        Stream { codec: if video.ten_bit() { "hevc".into() } else { video.codec.clone() }, ..video };
    all.extend(packer(&as_hevc));
    all.extend(finish_words(target));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key picture every second, 10 pictures a second; `open`: two pictures behind each key picture are shown before it.
    fn film(from: usize, to: usize, open: bool) -> Vec<Packet> {
        let one = |at: usize| {
            let key = at.is_multiple_of(10);
            let pts = match (open && at > 9, at % 10) {
                (true, 1 | 2) => at as f64 - 3.0,
                (true, 0) => at as f64,
                _ => at as f64,
            };
            Packet { pts: pts / 10.0, dts: Some(at as f64 / 10.0 - 0.2), key }
        };
        (from..to).map(one).collect()
    }

    #[test]
    fn what_ffprobe_tells() {
        let one = told("1.500000,1.400000,K__", 0.5).unwrap();
        assert!(one.pts == 1.0 && one.key && one.dts.is_some_and(|dts| (dts - 0.9).abs() < 1e-9));
        assert_eq!(told("1.5,N/A,___", 0.0), Some(Packet { pts: 1.5, dts: None, key: false }));
        assert_eq!(told("N/A,N/A,K__", 0.0), None);
    }

    #[test]
    fn broadcasts_are_unpacked_from_earlier() {
        let file = File { start: 1.4, ..File::default() };
        let all = |path: &str, from| {
            let (before, behind) = span_words(Path::new(path), &file, from, 2.0, 0.04);
            (before.join(" "), behind.join(" "))
        };
        assert_eq!(all("a.mkv", 20.0), ("-ss 19.990000 -t 1.990000".into(), String::new()));
        assert_eq!(all("a.TS", 20.0), ("-copyts -ss 5.000000".into(), "-ss 21.380000 -t 2.020000".into()));
        assert_eq!(all("a.m2ts", 9.0), ("-copyts".into(), "-ss 10.380000 -t 2.020000".into()));
    }

    #[test]
    fn a_part_has_whole_pictures() {
        let packets = film(10, 30, true);
        assert_eq!(
            (picture_at(&packets, 1.72), picture_at(&packets, 1.801), picture_at(&packets, 9.0)),
            (1.8, 1.8, 9.0)
        );
    }

    #[test]
    fn a_fast_part_begins_at_a_key_picture() {
        let packets = film(0, 30, false);
        assert_eq!((key_before(&packets, 1.7, 0.1), key_before(&packets, 2.0, 0.1)), (1.0, 2.0));
        // (Rounded a little down: it is still the picture that was seen.)
        assert_eq!(key_before(&packets, 1.99, 0.1), 2.0);
    }

    #[test]
    fn only_the_ends_are_packed_again() {
        let part = Span { from: 1.7, to: 5.4 };
        let all = pieces(&film(10, 60, false), &film(50, 60, false), part, 0.1).unwrap();
        assert_eq!(
            all,
            [Piece::Packed(1.7, 2.0), Piece::Copied(2.0, Some(4.8), 3.0), Piece::Packed(5.0, 5.4)]
        );
        // Pictures behind the last key picture that are shown before it are packed again, too.
        let all = pieces(&film(10, 60, true), &film(50, 60, true), part, 0.1).unwrap();
        assert_eq!(all[1..], [Piece::Copied(2.0, Some(4.8), 2.8), Piece::Packed(4.8, 5.4)]);
        // At key pictures nothing is packed again.
        let all =
            pieces(&film(10, 60, false), &film(50, 60, false), Span { from: 1.0, to: 5.0 }, 0.1).unwrap();
        assert_eq!(all, [Piece::Copied(1.0, Some(4.8), 4.0)]);
        // Between two of them everything is.
        let short = Span { from: 1.2, to: 1.8 };
        assert_eq!(
            pieces(&film(10, 30, false), &film(10, 30, false), short, 0.1).unwrap(),
            [Piece::Packed(1.2, 1.8)]
        );
    }

    #[test]
    fn what_can_be_joined() {
        let video =
            |codec: &str, form: &str| Stream { codec: codec.into(), form: form.into(), ..Stream::default() };
        assert!(can_join(&video("h264", "yuv420p")) && can_join(&video("hevc", "yuv420p10le")));
        assert!(!can_join(&video("h264", "yuv420p10le")) && !can_join(&video("vp9", "yuv420p")));
        assert!(!can_join(&Stream { interlaced: true, ..video("h264", "yuv420p") }));
        assert_eq!(
            (ending_for(Path::new("a.MP4")), ending_for(Path::new("a.avi"))),
            ("mp4".into(), "mkv".into())
        );
    }
}
