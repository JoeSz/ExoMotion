//! The file beside the film. One that is there already is never written over.
use std::io::Write;
use std::path::{Path, PathBuf};

/// `film`: `None` if it is no file of this computer. `words`: then its name comes from them.
pub fn save(
    film: Option<&Path>,
    words: &str,
    language: &str,
    instead: &Path,
    content: &str,
) -> std::io::Result<PathBuf> {
    // (It comes from the internet and becomes a part of a name.)
    let language: String =
        language.chars().filter(|letter| letter.is_ascii_alphanumeric() || *letter == '-').take(8).collect();
    let name = match film.and_then(Path::file_stem) {
        Some(name) => name.to_string_lossy().into_owned(),
        None => {
            let good = |letter: char| letter.is_alphanumeric() || matches!(letter, ' ' | '-' | '_');
            let name: String = words.chars().filter(|letter| good(*letter)).take(80).collect();
            if name.trim().is_empty() {
                "subtitles".into()
            } else {
                name.trim().to_string()
            }
        }
    };
    let beside = film.and_then(Path::parent).and_then(|folder| write(folder, &name, &language, content).ok());
    if let Some(file) = beside {
        return Ok(file);
    }
    std::fs::create_dir_all(instead)?;
    write(instead, &name, &language, content)
}

fn write(folder: &Path, name: &str, language: &str, content: &str) -> std::io::Result<PathBuf> {
    for number in 1.. {
        let more = if number == 1 { String::new() } else { format!(".{number}") };
        let file = folder.join(format!("{name}.{language}{more}.srt"));
        match std::fs::File::create_new(&file) {
            Ok(mut open) => {
                let written = open.write_all(content.as_bytes()).and_then(|()| open.sync_all());
                if written.is_err() {
                    let _ = std::fs::remove_file(&file);
                }
                return written.map(|()| file);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists && number < 100 => {}
            Err(err) => return Err(err),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beside_the_film_and_never_over_another_one() {
        let folder = std::env::temp_dir().join(format!("exo-save-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (film, instead) = (folder.join("Őszi film.1999.mkv"), folder.join("other"));
        let names = [(); 2].map(|()| save(Some(&film), "", "hu", &instead, "a").unwrap());
        assert_eq!(names, [folder.join("Őszi film.1999.hu.srt"), folder.join("Őszi film.1999.hu.2.srt")]);
        // The folder of the film is not there (as if nothing could be written there); no film at all.
        let gone = folder.join("gone/x.mkv");
        assert_eq!(save(Some(&gone), "", "../en", &instead, "b").unwrap(), instead.join("x.en.srt"));
        assert_eq!(save(None, "../A: film", "en", &instead, "c").unwrap(), instead.join("A film.en.srt"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
