//! Keeps the last minutes, and puts them into a file when that is wanted: ffmpeg writes short pieces into a folder of its own, the
//! old ones are deleted again.
use crate::plan::{enough, Coder, Way, Wishes, PIECE};
use crate::recording::{pack, News, Recording};
use crate::sound;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const NAME: &str = "exomotion-last-";
/// Open as long as the folder is used: nobody else can open it.
const IN_USE: &str = "in-use";

/// By their numbers; ffmpeg still writes the last one.
type Pieces = Vec<(u32, PathBuf)>;

fn pieces(folder: &Path) -> Pieces {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let numbered = |path: PathBuf| Some((path.file_stem()?.to_str()?.parse().ok()?, path));
    let mut all: Pieces = files.filter_map(|file| numbered(file.path())).collect();
    all.sort();
    all
}

/// Folders of a computer that stopped in the middle.
pub fn clean() {
    for folder in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let ours = folder.file_name().to_string_lossy().starts_with(NAME);
        #[cfg(windows)]
        let used = File::open(folder.path().join(IN_USE)).is_err_and(|err| err.raw_os_error() == Some(32));
        #[cfg(not(windows))]
        let used = File::open(folder.path().join(IN_USE)).is_ok_and(|file| file.try_lock().is_err());
        if ours && !used {
            let _ = std::fs::remove_dir_all(folder.path());
        }
    }
}

/// Wanted until the piece with this number is finished.
struct Wanted {
    until: u32,
    target: PathBuf,
}

pub struct Keeper {
    ffmpeg: PathBuf,
    folder: PathBuf,
    in_use: Option<File>,
    recording: Recording,
    minutes: u32,
    mp4: bool,
    looked: Instant,
    wanted: Option<Wanted>,
    saving: Option<Receiver<Result<PathBuf, String>>>,
}

/// What `Keeper::watch` has to tell.
pub enum Kept {
    News(News),
    Saved(PathBuf),
    NotSaved(String),
    /// It was told to stop.
    Ended,
}

impl Keeper {
    pub fn start(
        ffmpeg: &Path,
        how: (Way, Coder),
        mut wishes: Wishes,
        sounds: Vec<(String, sound::From)>,
        (minutes, mp4): (u32, bool),
    ) -> Result<Keeper, String> {
        let folder = std::env::temp_dir().join(format!("{NAME}{}", std::process::id()));
        let said = |err: std::io::Error| format!("{}: {err}", folder.display());
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(said)?;
        let mut alone = OpenOptions::new();
        alone.write(true).create(true).truncate(true);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut alone, 0);
        let in_use = alone.open(folder.join(IN_USE)).map_err(said)?;
        #[cfg(not(windows))]
        in_use.lock().map_err(said)?;
        // (ffmpeg puts the number there. A real % in the name of the folder has to be written twice.)
        let pieces = Path::new(&folder.to_string_lossy().replace('%', "%%")).join("%06d.mkv");
        wishes.target = pieces;
        wishes.pieces = true;
        let recording = match Recording::start(ffmpeg, how, wishes, sounds) {
            Ok(recording) => recording,
            Err(reason) => {
                drop(in_use);
                let _ = std::fs::remove_dir_all(&folder);
                return Err(reason);
            }
        };
        Ok(Keeper {
            ffmpeg: ffmpeg.into(),
            folder,
            in_use: Some(in_use),
            recording,
            minutes,
            mp4,
            looked: Instant::now(),
            wanted: None,
            saving: None,
        })
    }

    /// The last minutes into this file. It takes until the piece that is being written is finished: some seconds.
    pub fn save(&mut self, target: &Path) {
        if self.wanted.is_none() && self.saving.is_none() {
            let until = pieces(&self.folder).last().map_or(0, |(number, _)| *number);
            let target = target.with_extension(if self.mp4 { "mp4" } else { "mkv" });
            self.wanted = Some(Wanted { until, target });
        }
    }

    pub fn stop(&mut self) {
        self.recording.stop();
    }

    /// Some times a second. After `Failed` or `Ended` it is over.
    pub fn watch(&mut self) -> Vec<Kept> {
        self.recording.watch();
        let mut news: Vec<Kept> =
            self.recording.newly_silent().into_iter().map(|track| Kept::News(News::Silent(track))).collect();
        if let Some(saved) = self.saving.as_ref().and_then(|saving| saving.try_recv().ok()) {
            self.saving = None;
            news.push(saved.map_or_else(Kept::NotSaved, Kept::Saved));
        }
        let progress = self.recording.progress();
        let over = progress.ended.is_some();
        if !over && self.looked.elapsed() < Duration::from_millis(500) {
            return news;
        }
        self.looked = Instant::now();
        let mut all = pieces(&self.folder);
        let last = all.last().map_or(0, |(number, _)| *number);
        if let Some(wanted) = self.wanted.take_if(|wanted| over || last > wanted.until) {
            let done: Vec<PathBuf> = all
                .iter()
                .filter(|(number, _)| *number <= wanted.until)
                .map(|(_, file)| file.clone())
                .collect();
            let parts = done[done.len().saturating_sub(enough(self.minutes))..].to_vec();
            let (send, saving) = channel();
            let ffmpeg = self.ffmpeg.clone();
            std::thread::spawn(move || send.send(pack(&ffmpeg, &parts, &wanted.target)));
            self.saving = Some(saving);
        }
        // (While a file is made of them, none is deleted. The last one is still being written.)
        if self.saving.is_none() && self.wanted.is_none() {
            let old = all.len().saturating_sub(enough(self.minutes) + 1);
            for (_, file) in all.drain(..old) {
                let _ = std::fs::remove_file(file);
            }
        }
        match progress.ended {
            // (First the file that is still being made.)
            Some(_) if self.saving.is_some() => {}
            Some(Err(reason)) => news.push(Kept::News(News::Failed(reason))),
            Some(Ok(())) => news.push(Kept::Ended),
            None => {
                let bytes = all.iter().filter_map(|(_, file)| Some(file.metadata().ok()?.len())).sum();
                let whole = all.len().saturating_sub(1) as f64 * f64::from(PIECE);
                let seconds = progress.seconds.min(whole).min(f64::from(self.minutes) * 60.0);
                news.push(Kept::News(News::Progress { seconds, bytes, dropped: progress.dropped }));
            }
        }
        news
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.in_use = None;
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
