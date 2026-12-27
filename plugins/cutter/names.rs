//! The names of new files. Nothing is ever written over a file that is there.
use std::path::{Path, PathBuf};

/// Beside the file, or in the other folder when nothing can be written there.
pub fn folder(file: &Path, otherwise: &Path) -> PathBuf {
    let beside = file.parent().unwrap_or(Path::new("."));
    let trial = beside.join(format!(".exomotion-{}", std::process::id()));
    if std::fs::write(&trial, b"").is_ok() {
        let _ = std::fs::remove_file(&trial);
        return beside.to_path_buf();
    }
    let _ = std::fs::create_dir_all(otherwise);
    otherwise.to_path_buf()
}

/// "film (cut).mkv", then "film (cut 2).mkv" …
pub fn free(folder: &Path, stem: &str, word: &str, ending: &str) -> PathBuf {
    let name = |number: usize| match number {
        1 => format!("{stem} ({word}).{ending}"),
        number => format!("{stem} ({word} {number}).{ending}"),
    };
    let mut all = (1..).map(|number| folder.join(name(number)));
    all.find(|path| !path.exists()).unwrap_or_default()
}

/// "film.mkv" → "film.part.mkv": so it is called until it is complete and checked.
pub fn unfinished(target: &Path) -> PathBuf {
    let ending = target.extension().unwrap_or_default().to_string_lossy().into_owned();
    target.with_extension(format!("part.{ending}"))
}

pub fn stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Files that are only needed in between; they are gone with this.
#[derive(Default)]
pub struct Between(Vec<PathBuf>);

impl Between {
    pub fn add(&mut self, path: PathBuf) -> PathBuf {
        self.0.push(path.clone());
        path
    }
}

impl Drop for Between {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The list for `-f concat`; with the lengths, where they are known exactly.
pub fn list(parts: &[(PathBuf, Option<f64>)]) -> String {
    let line = |(part, seconds): &(PathBuf, Option<f64>)| {
        let name = part.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
        let length = seconds.map(|seconds| format!("duration {seconds:.6}\n")).unwrap_or_default();
        format!("file '{name}'\n{length}")
    };
    parts.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_written_over() {
        let folder = std::env::temp_dir().join(format!("exomotion-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = free(&folder, "a.b", "cut", "mkv");
        assert_eq!(first.file_name().unwrap(), "a.b (cut).mkv");
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(free(&folder, "a.b", "cut", "mkv").file_name().unwrap(), "a.b (cut 2).mkv");
        assert_eq!(unfinished(&first).file_name().unwrap(), "a.b (cut).part.mkv");
        assert_eq!(super::folder(&first, Path::new("/x")), folder);
        drop(Between(vec![first.clone()]));
        assert!(!first.exists());
        std::fs::remove_dir_all(folder).unwrap();
        let parts = [("C:\\it's.ts".into(), Some(1.5)), ("/b.ts".into(), None)];
        assert_eq!(list(&parts), "file 'C:/it'\\''s.ts'\nduration 1.500000\nfile '/b.ts'\n");
    }
}
