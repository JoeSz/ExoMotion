//! The names of the fonts on this computer, for the subtitles.
use std::sync::OnceLock;

static NAMES: OnceLock<Vec<String>> = OnceLock::new();

/// In the order of the alphabet; `None`: nobody has looked yet.
pub fn known() -> Option<&'static [String]> {
    NAMES.get().map(Vec::as_slice)
}

/// Reads the head of every font file: not on the thread of the window.
pub fn look() -> &'static [String] {
    NAMES.get_or_init(|| {
        let mut all = fontdb::Database::new();
        all.load_system_fonts();
        // (The first name is the English one, which mpv finds on every system.)
        sorted(all.faces().filter_map(|face| Some(face.families.first()?.0.clone())))
    })
}

fn sorted(names: impl Iterator<Item = String>) -> Vec<String> {
    // (Those with a dot or @ are parts of the system, not for users.)
    let mut names: Vec<String> =
        names.filter(|name| !name.is_empty() && !name.starts_with(['.', '@'])).collect();
    names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::sorted;

    #[test]
    fn each_name_once() {
        let names =
            ["Noto Serif", "arial", ".SF NS", "Noto Serif", "@Malgun", "", "DejaVu Sans"].map(String::from);
        assert_eq!(sorted(names.into_iter()), ["arial", "DejaVu Sans", "Noto Serif"]);
    }
}
