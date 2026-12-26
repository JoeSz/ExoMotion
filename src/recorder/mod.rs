//! Records the screen or a window: ffmpeg takes and packs the pictures, the sounds come from here (sound.rs).
#[cfg(windows)]
pub mod hotkey;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod plan;
#[cfg(windows)]
pub mod sound;
#[cfg(windows)]
pub mod sources;

#[cfg(windows)]
pub use work::*;

#[cfg(windows)]
mod work {
    use super::plan::{record, told, trial, Coder, Source, Told, Track, Way, Wishes, CODERS, WAYS};
    use super::sound::{self, Stream};
    use crate::web::command;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdin, Stdio};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    /// Longer than this no trial takes (a graphics card that sleeps needs two seconds).
    const TRIAL: Duration = Duration::from_secs(8);

    fn works(ffmpeg: &Path, way: Way, coder: Coder, source: &Source) -> bool {
        let started = command(ffmpeg)
            .args(trial(way, coder, source))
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
        let way = WAYS.into_iter().find(|way| works(ffmpeg, *way, Coder::X264, source))?;
        // The others all at once: one after the other they would take some seconds each.
        let coders = CODERS.into_iter().filter(|coder| coder.fits(way) && *coder != Coder::X264);
        let coder = std::thread::scope(|scope| {
            let trials: Vec<_> =
                coders.map(|coder| (coder, scope.spawn(move || works(ffmpeg, way, coder, source)))).collect();
            let good = trials.into_iter().map(|(coder, trial)| (coder, trial.join().unwrap_or(false)));
            good.filter(|(_, good)| *good).map(|(coder, _)| coder).collect::<Vec<_>>().first().copied()
        });
        Some((way, coder.unwrap_or(Coder::X264)))
    }

    /// ffmpeg: beside this program, loaded by its button, or that of the system.
    pub fn ffmpeg() -> Option<PathBuf> {
        let loaded = crate::load_mpv::ffmpeg_folder().map(|folder| folder.join("ffmpeg.exe"));
        loaded.filter(|place| place.is_file()).or_else(|| crate::web::find("ffmpeg"))
    }

    /// "2026-12-26 19.45.10": the name of a recording.
    pub fn name_of_now() -> String {
        // SAFETY: a plain call that fills the numbers.
        let now = unsafe {
            let mut now = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now);
            now
        };
        let (day, time) = ((now.wYear, now.wMonth, now.wDay), (now.wHour, now.wMinute, now.wSecond));
        format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", day.0, day.1, day.2, time.0, time.1, time.2)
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
        pub target: PathBuf,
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
                let pipe = format!(r"\\.\pipe\exomotion-{}-{number}", std::process::id());
                let (to_tell, silent) = (progress.clone(), name.clone());
                let failed = move |reason| lock(&to_tell).silent.push(format!("{silent}: {reason}"));
                streams.push(sound::start(from, &pipe, failed)?);
                wishes.tracks.push(Track { name, pipe });
            }
            let started = command(ffmpeg)
                .args(record(way, coder, &wishes))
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
                for line in
                    output.into_iter().flat_map(|out| BufReader::new(out).lines().map_while(Result::ok))
                {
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
            let target = wishes.target;
            Ok(Recording { input, child, progress, streams, target, stopping: None })
        }

        pub fn progress(&self) -> Progress {
            lock(&self.progress).clone()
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

        pub fn is_stopping(&self) -> bool {
            self.stopping.is_some()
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

    impl Drop for Recording {
        /// The program ends while it records: the file is finished first.
        fn drop(&mut self) {
            self.stop();
            let began = Instant::now();
            while self.progress().ended.is_none() && began.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}
