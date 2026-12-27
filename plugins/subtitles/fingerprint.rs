//! The fingerprint by which the service knows a file: its size, and the numbers in its first and its last 64 kB added up.
//! <https://opensubtitles.stoplight.io/docs/opensubtitles-api/xpbw6cpowt72j-hash-source-codes>
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const PART: usize = 64 * 1024;

pub fn of(file: &Path) -> Option<String> {
    let mut file = std::fs::File::open(file).ok()?;
    let size = file.metadata().ok()?.len();
    if size < 2 * PART as u64 {
        return None;
    }
    let mut sum = size;
    let mut part = vec![0; PART];
    for place in [SeekFrom::Start(0), SeekFrom::End(-(PART as i64))] {
        file.seek(place).ok()?;
        file.read_exact(&mut part).ok()?;
        for eight in part.as_chunks::<8>().0 {
            sum = sum.wrapping_add(u64::from_le_bytes(*eight));
        }
    }
    Some(format!("{sum:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_sum() {
        let path = std::env::temp_dir().join(format!("exo-print-{}", std::process::id()));
        // Only the first and the last part count; the numbers go round when they become too large.
        let mut content = vec![0_u8; 3 * PART];
        std::fs::write(&path, &content).unwrap();
        assert_eq!(of(&path).as_deref(), Some("0000000000030000"));
        content[..8].copy_from_slice(&u64::MAX.to_le_bytes());
        content[PART + 5] = 9;
        content[3 * PART - 8] = 2;
        std::fs::write(&path, &content).unwrap();
        assert_eq!(of(&path).as_deref(), Some("0000000000030001"));
        std::fs::write(&path, &content[..2 * PART - 1]).unwrap();
        assert_eq!(of(&path), None);
        std::fs::remove_file(&path).unwrap();
    }
}
