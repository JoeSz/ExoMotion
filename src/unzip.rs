//! Takes single files out of a .zip.
use std::io::{Error, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

struct Entry {
    name: String,
    packed: bool,
    size: u64,
    at: u64,
}

fn number(bytes: &[u8], at: usize, length: usize) -> u64 {
    bytes[at..at + length].iter().rev().fold(0, |sum, byte| sum << 8 | u64::from(*byte))
}

/// The list at the end of the file. (Without those over 4 GB.)
fn entries(file: &mut (impl Read + Seek)) -> Result<Vec<Entry>> {
    let bad = || Error::other("this is no .zip");
    let length = file.seek(SeekFrom::End(0))?;
    let tail = length.min(66_000);
    file.seek(SeekFrom::Start(length - tail))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    let place = end.windows(4).rposition(|four| four == b"PK\x05\x06").ok_or_else(bad)?;
    if end.len() < place + 22 {
        return Err(bad());
    }
    let (count, size, start) =
        (number(&end, place + 10, 2), number(&end, place + 12, 4), number(&end, place + 16, 4));
    if start + size > length {
        return Err(bad());
    }
    file.seek(SeekFrom::Start(start))?;
    let mut list = vec![0; size as usize];
    file.read_exact(&mut list)?;
    let (mut found, mut at) = (Vec::new(), 0);
    for _ in 0..count {
        if list.len() < at + 46 || &list[at..at + 4] != b"PK\x01\x02" {
            return Err(bad());
        }
        let [name, extra, note] = [28, 30, 32].map(|place| number(&list, at + place, 2) as usize);
        let text = list.get(at + 46..at + 46 + name).ok_or_else(bad)?;
        found.push(Entry {
            name: String::from_utf8_lossy(text).into_owned(),
            packed: number(&list, at + 10, 2) == 8,
            size: number(&list, at + 20, 4),
            at: number(&list, at + 42, 4),
        });
        at += 46 + name + extra + note;
    }
    Ok(found)
}

/// Writes the files whose path `wanted` accepts into `folder`, by their name alone: nothing can get out of the folder.
pub fn unzip(file: &mut (impl Read + Seek), folder: &Path, wanted: impl Fn(&str) -> bool) -> Result<usize> {
    let place = |path: &str| {
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
        let good = !name.is_empty() && name != ".." && !name.contains(':');
        (good && wanted(path)).then(|| name.into())
    };
    Ok(unzip_to(file, folder, place)?.len())
}

/// `place`: where in `folder` a file of the archive belongs; `None`: it is left out. Returns these places.
pub fn unzip_to(
    file: &mut (impl Read + Seek),
    folder: &Path,
    place: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in entries(file)? {
        let Some(place) = place(&entry.name) else { continue };
        file.seek(SeekFrom::Start(entry.at))?;
        let mut head = [0; 30];
        file.read_exact(&mut head)?;
        file.seek(SeekFrom::Current((number(&head, 26, 2) + number(&head, 28, 2)) as i64))?;
        let content = file.by_ref().take(entry.size);
        let target = folder.join(&place);
        target.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        let mut output = std::fs::File::create(target)?;
        if entry.packed {
            std::io::copy(&mut flate2::read::DeflateDecoder::new(content), &mut output)?;
        } else {
            let mut content = content;
            std::io::copy(&mut content, &mut output)?;
        }
        output.flush()?;
        found.push(place);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A .zip with these files, not packed.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut all, mut list) = (Vec::new(), Vec::new());
        let short = |number: usize| (number as u16).to_le_bytes();
        let long = |number: usize| (number as u32).to_le_bytes();
        for (name, content) in files {
            let at = all.len();
            all.extend([b"PK\x03\x04".as_slice(), &[0; 22], &short(name.len()), &short(0)].concat());
            all.extend([name.as_bytes(), content].concat());
            list.extend(
                [b"PK\x01\x02".as_slice(), &[0; 16], &long(content.len()), &long(content.len())].concat(),
            );
            list.extend([short(name.len()).as_slice(), &[0; 12], &long(at), name.as_bytes()].concat());
        }
        let (start, size) = (all.len(), list.len());
        all.extend(list);
        all.extend(
            [b"PK\x05\x06".as_slice(), &[0; 6], &short(files.len()), &long(size), &long(start), &[0; 2]]
                .concat(),
        );
        all
    }

    #[test]
    fn only_the_wanted_files_and_never_outside() {
        let folder = std::env::temp_dir().join(format!("exomotion-unzip-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let bytes = zip(&[
            ("a/bin/one.dll", b"first"),
            ("a/doc/two.txt", b"second"),
            ("a/bin/../../up.dll", b"third"),
        ]);
        let count = unzip(&mut Cursor::new(bytes), &folder, |name| name.contains("/bin/")).unwrap();
        assert_eq!(count, 2);
        assert_eq!(std::fs::read(folder.join("one.dll")).unwrap(), b"first");
        assert!(folder.join("up.dll").is_file() && !folder.join("two.txt").exists());
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(unzip(&mut Cursor::new(b"no zip at all".to_vec()), &folder, |_| true).is_err());
    }
}
