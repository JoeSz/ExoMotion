//! Files for the player: which ones it knows, the others of a folder, playlists (m3u) and what was opened last.
use std::path::{Path, PathBuf};

pub const VIDEOS: [&str; 22] = [
    "mkv", "mp4", "m4v", "avi", "mpg", "mpeg", "webm", "mov", "ts", "m2ts", "mts", "vob", "wmv", "asf",
    "flv", "3gp", "ogv", "ogm", "mxf", "divx", "rm", "rmvb",
];
pub const SOUND: [&str; 13] =
    ["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "wma", "ac3", "dts", "ape", "wv", "aiff"];
pub const SUBTITLES: [&str; 9] = ["srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi", "lrc"];
pub const LISTS: [&str; 2] = ["m3u", "m3u8"];
/// So many are remembered; the menu shows the newest ones.
const RECENT: usize = 500;

pub fn ending(file: &str) -> String {
    Path::new(file).extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_one_of(file: &str, endings: &[&str]) -> bool {
    endings.contains(&ending(file).as_str())
}

/// The files of a folder that can be played, in the order people expect: 2 before 10.
fn in_folder(folder: &Path, endings: &[&str]) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let files = entries.flatten().map(|entry| entry.path().to_string_lossy().into_owned());
    // (By the name alone: asking every file of a slow disk what it is takes long.)
    let mut files: Vec<String> = files.filter(|file| is_one_of(file, endings)).collect();
    files.sort_by(|a, b| natord::compare_ignore_case(a, b));
    files
}

/// The files beside this one of the same sort, videos or music, it included. Empty: there is no such folder.
pub fn beside(file: &str) -> Vec<String> {
    let endings = if is_one_of(file, &SOUND) { &SOUND[..] } else { &VIDEOS[..] };
    let files = Path::new(file).parent().map(|folder| in_folder(folder, endings)).unwrap_or_default();
    if files.iter().any(|other| other == file) {
        files
    } else {
        Vec::new()
    }
}

/// "file:///a%20b.mkv" as a path; other addresses stay as they are.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn from_uri(uri: &str) -> String {
    let Some(path) = uri.strip_prefix("file://") else { return uri.into() };
    let (mut bytes, mut rest) = (Vec::new(), path.as_bytes());
    while let [first, after @ ..] = rest {
        let code = after.get(..2).filter(|_| *first == b'%').and_then(|two| std::str::from_utf8(two).ok());
        match code.and_then(|two| u8::from_str_radix(two, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What was given, folders and playlists opened: the files to play.
pub fn unfold(given: &[String]) -> Vec<String> {
    let mut files = Vec::new();
    for one in given {
        let path = Path::new(one);
        if path.is_dir() {
            files.extend(in_folder(path, &[&VIDEOS[..], &SOUND].concat()));
        } else if let Some(list) = is_one_of(one, &LISTS).then(|| read_list(path)).flatten() {
            files.extend(list);
        } else {
            files.push(one.clone());
        }
    }
    files
}

/// A playlist file. `None`: it is not one for us (a live stream has the same ending, mpv plays that).
fn read_list(file: &Path) -> Option<Vec<String>> {
    let bytes = std::fs::read(file).ok()?;
    // Old lists are in the letters of old Windows: the names that need them are lost, the others are there.
    let text = String::from_utf8_lossy(&bytes);
    parse_list(&text, file.parent().unwrap_or(Path::new("")))
}

fn parse_list(text: &str, folder: &Path) -> Option<Vec<String>> {
    if text.contains("#EXT-X-") {
        return None;
    }
    let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    let entry = |line: &str| {
        if line.contains("://") {
            line.to_string()
        } else {
            // (`join` keeps an absolute path as it is.)
            folder.join(line).to_string_lossy().into_owned()
        }
    };
    Some(lines.filter(|line| !line.is_empty() && !line.starts_with('#')).map(entry).collect())
}

/// Files in the folder of the list or below it are written without that folder: the whole can be moved.
pub fn write_list(target: &Path, files: &[String]) -> std::io::Result<()> {
    std::fs::write(target, list_text(target.parent().unwrap_or(Path::new("")), files))
}

fn list_text(folder: &Path, files: &[String]) -> String {
    let mut text = String::from("#EXTM3U\n");
    for file in files {
        let inside = Path::new(file).strip_prefix(folder).ok().filter(|_| !folder.as_os_str().is_empty());
        text += &inside.map_or_else(|| file.clone(), |file| file.to_string_lossy().into_owned());
        text.push('\n');
    }
    text
}

/// What was opened last, the newest first; one file, one line each.
pub struct Recent {
    place: Option<PathBuf>,
    pub files: Vec<String>,
}

impl Recent {
    pub fn load(place: Option<PathBuf>) -> Recent {
        let text = place.as_ref().and_then(|place| std::fs::read_to_string(place).ok()).unwrap_or_default();
        Recent { place, files: text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect() }
    }

    pub fn add(&mut self, file: &str) {
        if self.files.first().is_some_and(|first| first == file) || file.contains('\n') {
            return;
        }
        self.files.retain(|other| other != file);
        self.files.insert(0, file.into());
        self.files.truncate(RECENT);
        self.save();
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.save();
    }

    fn save(&self) {
        let Some(place) = &self.place else { return };
        let folder = place.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(err) = folder.and_then(|()| std::fs::write(place, self.files.join("\n"))) {
            eprintln!("exomotion: {}: {err}", place.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("exomotion-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for file in files {
            std::fs::write(folder.join(file), "").unwrap();
        }
        folder
    }

    fn names(files: &[String]) -> Vec<String> {
        files.iter().map(|file| crate::player::name(file)).collect()
    }

    #[test]
    fn beside_a_video_are_videos_in_natural_order() {
        let place = folder("beside", &["Rész 10.mkv", "rész 2.MKV", "Rész 1.mp4", "song.mp3", "Rész 1.srt"]);
        let file = |name: &str| place.join(name).to_string_lossy().into_owned();
        assert_eq!(names(&beside(&file("Rész 10.mkv"))), ["Rész 1.mp4", "rész 2.MKV", "Rész 10.mkv"]);
        assert_eq!(names(&beside(&file("song.mp3"))), ["song.mp3"]);
        assert!(beside(&file("gone.mkv")).is_empty() && beside("https://example.org/a.mkv").is_empty());
        assert_eq!(unfold(&[place.to_string_lossy().into_owned()]).len(), 4);
        std::fs::remove_dir_all(&place).unwrap();
    }

    #[test]
    fn lists_can_be_moved_with_their_files() {
        let files = ["/films/a/1.mkv".to_string(), "/other/ő.mkv".into(), "https://example.org/x".into()];
        let text = list_text(Path::new("/films"), &files);
        assert_eq!(text, "#EXTM3U\na/1.mkv\n/other/ő.mkv\nhttps://example.org/x\n");
        if cfg!(unix) {
            let moved = parse_list(&text, Path::new("/new")).unwrap();
            assert_eq!(moved, ["/new/a/1.mkv", "/other/ő.mkv", "https://example.org/x"]);
        }
    }

    #[test]
    fn files_can_come_as_addresses() {
        assert_eq!(from_uri("file:///a/%C5%90szi%20film%20100%.mkv"), "/a/Őszi film 100%.mkv");
        assert_eq!(from_uri("https://example.org/a%20b"), "https://example.org/a%20b");
    }

    #[test]
    fn a_live_stream_is_no_playlist() {
        assert_eq!(parse_list("#EXTM3U\n#EXT-X-VERSION:3\npart1.ts\n", Path::new("/a")), None);
        assert_eq!(parse_list("\u{feff}\n# text\n\n", Path::new("/a")), Some(Vec::new()));
    }

    #[test]
    fn recent_files_are_there_once_and_the_newest_first() {
        let mut recent = Recent { place: None, files: Vec::new() };
        for file in ["a", "b", "a", "a"] {
            recent.add(file);
        }
        assert_eq!(recent.files, ["a", "b"]);
        for number in 0..RECENT + 5 {
            recent.add(&number.to_string());
        }
        assert_eq!(recent.files.len(), RECENT);
    }
}
