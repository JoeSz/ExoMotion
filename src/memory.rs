//! What is remembered of every video: where it was left, its look, its tracks, bookmarks. One SQLite file beside the settings,
//! without a limit of how many. A video is known by its content, so it is found again under another name in another folder.
use crate::look::Look;
use crate::sound::Sound;
use rusqlite::{params, Connection, OptionalExtension};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// From here on it counts as seen, and begins from the beginning the next time.
const SEEN: f64 = 0.95;
/// Who has seen less than this has only looked in; and what is shorter needs no memory of its place.
const WORTH_IT: f64 = 60.0;
const SHORT: f64 = 180.0;
/// Of so many bytes at the beginning, in the middle and at the end the fingerprint is made.
const PIECE: u64 = 1 << 16;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memo {
    /// In seconds; 0: from the beginning.
    pub position: f64,
    pub duration: f64,
    pub seen: bool,
    /// The numbers of tracks inside the video or the files beside it; `None`: nobody has chosen.
    pub video: Option<String>,
    pub audio: Option<String>,
    pub subtitle: Option<String>,
    pub second_subtitle: Option<String>,
    /// `None`: the usual one.
    pub look: Option<Look>,
    pub sound: Option<Sound>,
}

/// Seen, or so nearly that only the names at the end are missing.
pub fn is_seen(position: f64, duration: f64) -> bool {
    duration > 0.0 && position >= duration * SEEN
}

/// Where to go on the next time.
pub fn place_to_go_on(position: f64, duration: f64) -> f64 {
    if duration < SHORT || position < WORTH_IT || is_seen(position, duration) {
        0.0
    } else {
        position
    }
}

/// Two videos with the same key are the same one. It reads 192 kB, however large the file is. `None`: it cannot be read.
pub fn key(file: &str) -> Option<String> {
    if file.contains("://") {
        return Some(format!("address:{file}"));
    }
    let mut opened = std::fs::File::open(file).ok()?;
    let size = opened.metadata().ok().filter(std::fs::Metadata::is_file)?.len();
    // FNV-1a with 128 bits: it has to tell files apart, not to withstand anybody.
    let mut sum: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    let mut piece = Vec::new();
    for at in [0, (size / 2).saturating_sub(PIECE / 2), size.saturating_sub(PIECE)] {
        piece.clear();
        opened.seek(SeekFrom::Start(at)).ok()?;
        opened.by_ref().take(PIECE).read_to_end(&mut piece).ok()?;
        for byte in &piece {
            sum = (sum ^ u128::from(*byte)).wrapping_mul(0x0100_0000_0000_0000_0000_013b);
        }
    }
    Some(format!("{size:x}-{sum:032x}"))
}

pub struct Memory {
    data: Connection,
}

impl Memory {
    pub fn open(place: Option<&Path>) -> Result<Memory, String> {
        let make = || -> rusqlite::Result<Connection> {
            let data = match place {
                Some(place) => Connection::open(place)?,
                None => Connection::open_in_memory()?,
            };
            data.busy_timeout(std::time::Duration::from_millis(500))?;
            // (Written every few seconds: a power cut may cost the last of them, never the file.)
            data.execute_batch(
                "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;
                 CREATE TABLE IF NOT EXISTS videos (
                     key TEXT PRIMARY KEY, name TEXT NOT NULL, position REAL NOT NULL, duration REAL NOT NULL,
                     seen INTEGER NOT NULL, audio TEXT, subtitle TEXT, second_subtitle TEXT, look TEXT, sound TEXT,
                     changed INTEGER NOT NULL
                 ) WITHOUT ROWID;
                 CREATE TABLE IF NOT EXISTS bookmarks (
                     key TEXT NOT NULL, time REAL NOT NULL, PRIMARY KEY (key, time)
                 ) WITHOUT ROWID;
                 -- (Of its own, so that an older version can still write into the first one.)
                 CREATE TABLE IF NOT EXISTS video_tracks (key TEXT PRIMARY KEY, track TEXT NOT NULL) WITHOUT ROWID;",
            )?;
            Ok(data)
        };
        if let Some(folder) = place.and_then(Path::parent) {
            std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
        }
        Ok(Memory { data: make().map_err(|err| err.to_string())? })
    }

    /// Never fails: what cannot be read or written is told and otherwise as if it was not there.
    fn tell<T>(result: rusqlite::Result<T>) -> Option<T> {
        result.map_err(|err| eprintln!("exomotion: memory: {err}")).ok()
    }

    pub fn find(&self, key: &str) -> Option<Memo> {
        let ask = "SELECT position, duration, seen, audio, subtitle, second_subtitle, look, sound FROM videos WHERE key = ?1";
        let read = |row: &rusqlite::Row<'_>| {
            let (look, sound): (Option<String>, Option<String>) = (row.get(6)?, row.get(7)?);
            Ok(Memo {
                position: row.get(0)?,
                duration: row.get(1)?,
                seen: row.get(2)?,
                video: None,
                audio: row.get(3)?,
                subtitle: row.get(4)?,
                second_subtitle: row.get(5)?,
                look: look.and_then(|look| serde_json::from_str(&look).ok()),
                sound: sound.and_then(|sound| serde_json::from_str(&sound).ok()),
            })
        };
        let mut memo = Self::tell(self.data.query_row(ask, [key], read).optional()).flatten()?;
        let ask = "SELECT track FROM video_tracks WHERE key = ?1";
        memo.video = Self::tell(self.data.query_row(ask, [key], |row| row.get(0)).optional()).flatten();
        Some(memo)
    }

    pub fn save(&self, key: &str, name: &str, memo: &Memo) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let look = memo.look.as_ref().and_then(|look| serde_json::to_string(look).ok());
        let sound = memo.sound.as_ref().and_then(|sound| serde_json::to_string(sound).ok());
        let write = "INSERT OR REPLACE INTO videos VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
        let values = params![
            key,
            name,
            memo.position,
            memo.duration,
            memo.seen,
            memo.audio,
            memo.subtitle,
            memo.second_subtitle,
            look,
            sound,
            now
        ];
        Self::tell(self.data.execute(write, values));
        if let Some(track) = &memo.video {
            let write = "INSERT OR REPLACE INTO video_tracks VALUES (?1, ?2)";
            Self::tell(self.data.execute(write, [key, track]));
        }
    }

    pub fn bookmarks(&self, key: &str) -> Vec<f64> {
        let read = || -> rusqlite::Result<Vec<f64>> {
            let mut ask = self.data.prepare("SELECT time FROM bookmarks WHERE key = ?1 ORDER BY time")?;
            let times = ask.query_map([key], |row| row.get(0))?;
            times.collect()
        };
        Self::tell(read()).unwrap_or_default()
    }

    /// Sets a bookmark (whole seconds), or takes it away if there is one.
    pub fn toggle_bookmark(&self, key: &str, time: f64) -> bool {
        let time = time.floor();
        let gone = Self::tell(
            self.data.execute("DELETE FROM bookmarks WHERE key = ?1 AND time = ?2", params![key, time]),
        );
        if gone != Some(0) {
            return false;
        }
        Self::tell(self.data.execute("INSERT INTO bookmarks VALUES (?1, ?2)", params![key, time])).is_some()
    }

    /// `None`: all of them.
    pub fn forget(&self, key: Option<&str>) {
        for table in ["videos", "bookmarks", "video_tracks"] {
            Self::tell(match key {
                Some(key) => self.data.execute(&format!("DELETE FROM {table} WHERE key = ?1"), [key]),
                None => self.data.execute(&format!("DELETE FROM {table}"), []),
            });
        }
        if key.is_none() {
            // So that nothing of it stays in the file.
            Self::tell(self.data.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;"));
        }
    }
}

pub fn place() -> Option<PathBuf> {
    crate::settings::data("memory.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_middle_of_a_film_is_a_place_to_go_on() {
        assert_eq!(place_to_go_on(2530.0, 6000.0), 2530.0);
        // Only looked in, nearly at the end, a short clip.
        assert_eq!(place_to_go_on(20.0, 6000.0), 0.0);
        assert_eq!(place_to_go_on(5800.0, 6000.0), 0.0);
        assert_eq!(place_to_go_on(90.0, 120.0), 0.0);
    }

    #[test]
    fn a_video_is_known_under_another_name() {
        let folder = std::env::temp_dir().join(format!("exomotion-memory-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str, content: &[u8]| {
            let place = folder.join(name);
            std::fs::write(&place, content).unwrap();
            place.to_string_lossy().into_owned()
        };
        let mut film = vec![7_u8; 400_000];
        let first = key(&file("a.mkv", &film)).unwrap();
        assert_eq!(key(&file("Másik név.mkv", &film)).unwrap(), first);
        // Another end, another middle, another length.
        *film.last_mut().unwrap() = 8;
        assert_ne!(key(&file("b.mkv", &film)).unwrap(), first);
        *film.last_mut().unwrap() = 7;
        film[200_000] = 8;
        assert_ne!(key(&file("b.mkv", &film)).unwrap(), first);
        assert_ne!(key(&file("b.mkv", &[7; 400_001])).unwrap(), first);
        assert!(key(&file("empty.mkv", &[])).is_some() && key("/gone.mkv").is_none());
        assert_eq!(key("https://example.org/a").as_deref(), Some("address:https://example.org/a"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn remembers_and_forgets() {
        let memory = Memory::open(None).unwrap();
        assert_eq!(memory.find("a"), None);
        let look = Look { brightness: 20, ..Look::default() };
        let memo = Memo {
            position: 100.0,
            duration: 6000.0,
            audio: Some("2".into()),
            look: Some(look),
            sound: Some(Sound { level: true, ..Sound::default() }),
            ..Memo::default()
        };
        memory.save("a", "Film.mkv", &memo);
        memory.save("b", "Other.mkv", &Memo::default());
        assert_eq!(memory.find("a"), Some(memo));
        assert!(memory.toggle_bookmark("a", 61.7) && memory.toggle_bookmark("a", 5.0));
        assert_eq!(memory.bookmarks("a"), [5.0, 61.0]);
        assert!(!memory.toggle_bookmark("a", 61.2));
        assert_eq!(memory.bookmarks("a"), [5.0]);
        memory.forget(Some("a"));
        assert!(memory.find("a").is_none() && memory.bookmarks("a").is_empty() && memory.find("b").is_some());
        memory.forget(None);
        assert_eq!(memory.find("b"), None);
    }
}
