//! One recording: ffmpeg takes and packs the pictures, the sounds come from here (sound.rs).
use crate::plan::{
    finish, list_of, record, told, trial, Coder, Source, Told, Track, Way, Wishes, CODERS, WAYS,
};
use crate::sound::{self, Stream};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Longer than this no trial takes (a graphics card that sleeps needs two seconds).
const TRIAL: Duration = Duration::from_secs(8);

/// Runs a program without a window of its own.
pub fn command(program: &Path) -> Command {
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

/// `-thread_queue_size` before a source: ffmpeg 9 does not know it any more, older ones lose sounds without it. So it is tried once.
pub fn fitting(ffmpeg: &Path, words: Vec<String>) -> Vec<String> {
    static KNOWS: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);
    const QUEUE: &str = "-thread_queue_size";
    if !words.iter().any(|word| word == QUEUE) {
        return words;
    }
    let mut knows = lock(&KNOWS);
    if knows.as_ref().is_none_or(|(asked, _)| asked != ffmpeg) {
        let trial = "-v error -thread_queue_size 8 -f lavfi -i anullsrc -t 0.01 -f null -";
        let done =
            command(ffmpeg).args(trial.split(' ')).stdout(Stdio::null()).stderr(Stdio::null()).status();
        *knows = Some((ffmpeg.into(), done.is_ok_and(|status| status.success())));
    }
    if knows.as_ref().is_some_and(|(_, knows)| *knows) {
        return words;
    }
    without(words, QUEUE)
}

/// Without this word and the one behind it.
fn without(words: Vec<String>, name: &str) -> Vec<String> {
    let mut words = words.into_iter();
    let mut all = Vec::new();
    while let Some(word) = words.next() {
        if word == name {
            words.next();
        } else {
            all.push(word);
        }
    }
    all
}

fn works(ffmpeg: &Path, way: Way, coder: Coder, source: &Source) -> bool {
    let started = command(ffmpeg)
        .args(fitting(ffmpeg, trial(way, coder, source)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = started else { return false };
    let began = Instant::now();
    while began.elapsed() < TRIAL {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// The best that works on this computer. Waits: some seconds.
pub fn find_way(ffmpeg: &Path, source: &Source) -> Option<(Way, Coder)> {
    // First whether the picture can be taken at all, with the coder that works everywhere.
    let ways: &[Way] = if *source == Source::Portal { &[Way::Portal] } else { WAYS };
    let way = ways.iter().copied().find(|way| works(ffmpeg, *way, Coder::X264, source))?;
    // The others all at once: one after the other they would take some seconds each.
    let coders = CODERS.iter().copied().filter(|coder| coder.fits(way) && *coder != Coder::X264);
    let coder = std::thread::scope(|scope| {
        let trials: Vec<_> =
            coders.map(|coder| (coder, scope.spawn(move || works(ffmpeg, way, coder, source)))).collect();
        let good = trials.into_iter().map(|(coder, trial)| (coder, trial.join().unwrap_or(false)));
        good.filter(|(_, good)| *good).map(|(coder, _)| coder).collect::<Vec<_>>().first().copied()
    });
    Some((way, coder.unwrap_or(Coder::X264)))
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub seconds: f64,
    pub bytes: u64,
    pub dropped: u64,
    /// ffmpeg has ended; the reason, if it was not asked to.
    pub ended: Option<Result<(), String>>,
    /// Tracks that stay silent, and why.
    pub silent: Vec<String>,
}

pub struct Recording {
    input: Option<ChildStdin>,
    child: Arc<Mutex<Child>>,
    progress: Arc<Mutex<Progress>>,
    streams: Vec<Stream>,
    /// Wayland: what gives the pictures; it ends with this.
    #[cfg(not(windows))]
    _feeder: Option<crate::portal::Feeder>,
    stopping: Option<Instant>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

impl Recording {
    /// `sounds`: their names for people, and where they come from.
    pub fn start(
        ffmpeg: &Path,
        (way, coder): (Way, Coder),
        mut wishes: Wishes,
        sounds: Vec<(String, sound::From)>,
    ) -> Result<Recording, String> {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let mut streams = Vec::new();
        for (number, (name, from)) in sounds.into_iter().enumerate() {
            let (to_tell, silent) = (progress.clone(), name.clone());
            let failed = move |reason| lock(&to_tell).silent.push(format!("{silent}: {reason}"));
            #[cfg(windows)]
            let (stream, input) = {
                let pipe = format!(r"\\.\pipe\exomotion-{}-{number}", std::process::id());
                // (48000 Hz, two channels, f32.)
                let form = "-f f32le -ar 48000 -ac 2 -thread_queue_size 1024 -i";
                let mut input: Vec<String> = form.split(' ').map(String::from).collect();
                input.push(pipe.clone());
                (sound::start(from, &pipe, failed)?, input)
            };
            #[cfg(not(windows))]
            let (stream, input) = {
                let _ = number;
                sound::start(&from, failed)
            };
            streams.push(stream);
            wishes.tracks.push(Track { name, input });
        }
        #[cfg(not(windows))]
        let feeder = if wishes.source == Source::Portal {
            let (feeder, source) = crate::portal::Feeder::start(wishes.fps)?;
            wishes.source = source;
            Some(feeder)
        } else {
            None
        };
        let started = command(ffmpeg)
            .args(fitting(ffmpeg, record(way, coder, &wishes)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match started {
            Ok(child) => child,
            Err(err) => {
                streams.into_iter().for_each(Stream::end);
                return Err(err.to_string());
            }
        };
        let (input, output, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let child = Arc::new(Mutex::new(child));
        let (telling, ending) = (progress.clone(), child.clone());
        std::thread::spawn(move || {
            // (Both at once: a full pipe would stop it.)
            let reason = std::thread::spawn(move || {
                let mut text = String::new();
                // (Only the beginning of it: something may be told with every picture.)
                if let Some(mut errors) = errors {
                    let _ = (&mut errors).take(4000).read_to_string(&mut text);
                    let _ = std::io::copy(&mut errors, &mut std::io::sink());
                }
                text
            });
            for line in output.into_iter().flat_map(|out| BufReader::new(out).lines().map_while(Result::ok)) {
                let mut progress = lock(&telling);
                match told(&line) {
                    Some(Told::Time(seconds)) => progress.seconds = seconds,
                    Some(Told::Size(bytes)) => progress.bytes = bytes,
                    Some(Told::Dropped(dropped)) => progress.dropped = dropped,
                    None => {}
                }
            }
            let reason = reason.join().unwrap_or_default();
            let good = lock(&ending).wait().is_ok_and(|status| status.success());
            let last = reason.trim().lines().last().unwrap_or("ffmpeg").to_string();
            lock(&telling).ended = Some(if good { Ok(()) } else { Err(last) });
        });
        Ok(Recording {
            input,
            child,
            progress,
            streams,
            #[cfg(not(windows))]
            _feeder: feeder,
            stopping: None,
        })
    }

    pub fn progress(&self) -> Progress {
        lock(&self.progress).clone()
    }

    /// The tracks that stay silent, each one told once.
    pub fn newly_silent(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.progress).silent)
    }

    /// Asks ffmpeg to end: it writes what it still has. `progress` tells when that is done.
    pub fn stop(&mut self) {
        if self.stopping.is_some() {
            return;
        }
        self.stopping = Some(Instant::now());
        // Beside: the sounds may wait for ffmpeg and ffmpeg for the sounds, but the window for nobody.
        let (input, streams) = (self.input.take(), std::mem::take(&mut self.streams));
        streams.iter().for_each(Stream::ask_to_end);
        std::thread::spawn(move || {
            if let Some(mut input) = input {
                let _ = input.write_all(b"q");
                let _ = input.flush();
            }
            streams.into_iter().for_each(Stream::end);
        });
    }

    /// It does not end by itself: then by force. The file can be played all the same.
    pub fn watch(&mut self) {
        let too_long = self.stopping.is_some_and(|since| since.elapsed() > Duration::from_secs(15));
        if too_long && self.progress().ended.is_none() {
            // (`wait` in the thread above holds the lock only once the output has ended.)
            if let Ok(mut child) = self.child.try_lock() {
                let _ = child.kill();
            }
        }
    }
}

/// A recording from its beginning to its end, with pauses: every part between them is a file of its own until the end.
pub struct Session {
    ffmpeg: PathBuf,
    how: (Way, Coder),
    wishes: Wishes,
    sounds: Vec<(String, sound::From)>,
    /// Where it shall be at last; .mp4 or .mkv.
    target: PathBuf,
    parts: Vec<PathBuf>,
    /// Of the parts that are finished.
    seconds: f64,
    bytes: u64,
    dropped: u64,
    now: Option<Recording>,
    wants_pause: bool,
    paused: bool,
    stopping: bool,
    finishing: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
}

/// What `Session::watch` has to tell.
pub enum News {
    Progress { seconds: f64, bytes: u64, dropped: u64 },
    Silent(String),
    Paused,
    Recorded(PathBuf),
    Failed(String),
}

impl Session {
    pub fn start(
        ffmpeg: &Path,
        how: (Way, Coder),
        wishes: Wishes,
        sounds: Vec<(String, sound::From)>,
        mp4: bool,
    ) -> Result<Session, String> {
        let target = wishes.target.with_extension(if mp4 { "mp4" } else { "mkv" });
        let mut session = Session {
            ffmpeg: ffmpeg.into(),
            how,
            wishes,
            sounds,
            target,
            parts: Vec::new(),
            seconds: 0.0,
            bytes: 0,
            dropped: 0,
            now: None,
            wants_pause: false,
            paused: false,
            stopping: false,
            finishing: None,
        };
        session.next_part()?;
        Ok(session)
    }

    fn next_part(&mut self) -> Result<(), String> {
        let mut wishes = self.wishes.clone();
        // (The first one has the name of the whole: without a pause it is the whole.)
        if !self.parts.is_empty() {
            let name = self.wishes.target.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            wishes.target =
                self.wishes.target.with_file_name(format!("{name} ({}).mkv", self.parts.len() + 1));
        }
        let part = wishes.target.clone();
        self.now = Some(Recording::start(&self.ffmpeg, self.how, wishes, self.sounds.clone())?);
        self.parts.push(part);
        Ok(())
    }

    pub fn pause(&mut self) {
        if let Some(now) = self.now.as_mut().filter(|_| !self.stopping) {
            self.wants_pause = true;
            now.stop();
        }
    }

    pub fn go_on(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.paused) {
            return Ok(());
        }
        self.next_part()
    }

    pub fn stop(&mut self) {
        self.stopping = true;
        self.paused = false;
        match &mut self.now {
            Some(now) => now.stop(),
            None if self.finishing.is_none() => self.finish(),
            None => {}
        }
    }

    /// Puts the parts together, if there are some, and into the wanted format: beside, as it may take a while.
    fn finish(&mut self) {
        let (send, finishing) = std::sync::mpsc::channel();
        let (ffmpeg, parts, target) = (self.ffmpeg.clone(), self.parts.clone(), self.target.clone());
        std::thread::spawn(move || send.send(put_together(&ffmpeg, &parts, &target)));
        self.finishing = Some(finishing);
    }

    /// Some times a second. After `Recorded` or `Failed` it is over.
    pub fn watch(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        if let Some(result) = self.finishing.as_ref().and_then(|finishing| finishing.try_recv().ok()) {
            news.push(match result {
                Ok(file) => News::Recorded(file),
                Err(reason) => News::Failed(reason),
            });
            return news;
        }
        let Some(now) = &mut self.now else { return news };
        now.watch();
        news.extend(now.newly_silent().into_iter().map(News::Silent));
        let progress = now.progress();
        news.push(News::Progress {
            seconds: self.seconds + progress.seconds,
            bytes: self.bytes + progress.bytes,
            dropped: self.dropped + progress.dropped,
        });
        let Some(ended) = progress.ended else { return news };
        self.now = None;
        self.seconds += progress.seconds;
        self.bytes += progress.bytes;
        self.dropped += progress.dropped;
        match ended {
            // (What was recorded before the problem is kept: the user finds it in the folder.)
            Err(reason) => news.push(News::Failed(reason)),
            Ok(()) if std::mem::take(&mut self.wants_pause) && !self.stopping => {
                self.paused = true;
                news.push(News::Paused);
            }
            Ok(()) => self.finish(),
        }
        news
    }
}

fn put_together(ffmpeg: &Path, parts: &[PathBuf], target: &Path) -> Result<PathBuf, String> {
    if parts == [target] {
        return Ok(target.into());
    }
    let new = beside(ffmpeg, parts, target)?;
    // Only now the parts may go: they are ours, and everything is in the new file.
    for part in parts {
        let _ = std::fs::remove_file(part);
    }
    std::fs::rename(&new, target).map_err(|err| err.to_string())?;
    Ok(target.into())
}

/// Makes one file of the parts, which stay as they are.
pub fn pack(ffmpeg: &Path, parts: &[PathBuf], target: &Path) -> Result<PathBuf, String> {
    let new = beside(ffmpeg, parts, target)?;
    std::fs::rename(&new, target).map_err(|err| err.to_string())?;
    Ok(target.into())
}

/// Under another name until it is complete: nothing is lost when it does not work.
fn beside(ffmpeg: &Path, parts: &[PathBuf], target: &Path) -> Result<PathBuf, String> {
    let [first, others @ ..] = parts else { return Err("no part".into()) };
    let ending = target.extension().unwrap_or_default().to_string_lossy().into_owned();
    let new = target.with_extension(format!("new.{ending}"));
    let list = target.with_extension("txt");
    let words = if others.is_empty() {
        finish(None, &first.to_string_lossy(), &new.to_string_lossy())
    } else {
        std::fs::write(&list, list_of(parts)).map_err(|err| err.to_string())?;
        finish(Some(&list.to_string_lossy()), "", &new.to_string_lossy())
    };
    let done = command(ffmpeg).args(words).output();
    let _ = std::fs::remove_file(&list);
    let done = done.map_err(|err| err.to_string())?;
    let there = std::fs::metadata(&new).is_ok_and(|meta| meta.len() > 0);
    if !done.status.success() || !there {
        let _ = std::fs::remove_file(&new);
        let why = String::from_utf8_lossy(&done.stderr).trim().lines().last().unwrap_or("ffmpeg").to_string();
        return Err(format!("{why} ({})", first.display()));
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_ffmpeg_does_not_know_any_more() {
        let words: Vec<String> = "-f pulse -q 8 -i a -q 9 -i b".split(' ').map(String::from).collect();
        assert_eq!(without(words, "-q").join(" "), "-f pulse -i a -i b");
    }
}
