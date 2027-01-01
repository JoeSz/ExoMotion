//! The names of the fonts on this computer, for the subtitles.
use std::sync::OnceLock;

static NAMES: OnceLock<Vec<String>> = OnceLock::new();
static USUAL: OnceLock<String> = OnceLock::new();

/// In the order of the alphabet; `None`: nobody has looked yet.
pub fn known() -> Option<&'static [String]> {
    NAMES.get().map(Vec::as_slice)
}

pub fn is_usual_known() -> bool {
    USUAL.get().is_some()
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

/// The one for "sans-serif", by its own name, and one that has all the usual letters and signs. With the general name mpv may take one
/// for Arabic first, on Fedora for instance: that one has digits and "!", but no "A" and no "/", and what comes out of two fonts has two sizes
/// (the owner, 2027-01-01). And Slint mixes up the letters in italics. Asks another program: not on the thread of the window.
pub fn usual() -> &'static str {
    USUAL.get_or_init(|| {
        if cfg!(windows) {
            return "Arial".into();
        }
        // (Everything of ASCII, and some letters of Hungarian and German.)
        let wanted = "sans-serif:charset=20-7e c1 df e1 e9 f6 fc 151 171";
        let asked = std::process::Command::new("fc-match").args(["-f", "%{family[0]}", wanted]).output();
        let told = asked.ok().map(|answer| String::from_utf8_lossy(&answer.stdout).trim().to_string());
        told.filter(|name| !name.is_empty()).unwrap_or_else(|| {
            let there = |name: &String| look().contains(name);
            let often = ["Noto Sans", "DejaVu Sans", "Liberation Sans", "Adwaita Sans", "Ubuntu Sans"];
            often.map(String::from).into_iter().find(there).unwrap_or_default()
        })
    })
}

/// What mpv is told when nobody has chosen a font. Until `usual` has an answer it is the general name.
pub fn for_mpv() -> &'static str {
    USUAL.get().map(String::as_str).filter(|name| !name.is_empty()).unwrap_or("sans-serif")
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
