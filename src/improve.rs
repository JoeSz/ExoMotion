//! "Improve the picture": what a photographer does by hand to make a good picture out of a flat one, measured in the picture itself. The same looks as in
//! ExoImageViewer (src/edit/enhance.rs there), but done by the graphics card while the film plays: src/improve.glsl. The file on the disk stays as it is.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Improve {
    #[default]
    Off,
    /// Better, but nobody notices that something was done.
    Natural,
    /// The postcard: depth, deep sky, strong colors.
    Wow,
    /// A film that is too dark.
    Dark,
}

pub const IMPROVES: [Improve; 4] = [Improve::Off, Improve::Natural, Improve::Wow, Improve::Dark];

const TEXT: &str = include_str!("improve.glsl");

impl Improve {
    fn name(self) -> &'static str {
        match self {
            Improve::Off => "off",
            Improve::Natural => "natural",
            Improve::Wow => "wow",
            Improve::Dark => "dark",
        }
    }

    /// How strong each step is: the numbers of ExoImageViewer.
    fn recipe(self) -> [(&'static str, f64); 14] {
        let names = [
            "WHITE_BALANCE",
            "HAZE",
            "WHITE_FROM",
            "TARGET",
            "TOWARD",
            "EXPONENT_FROM",
            "EXPONENT_TO",
            "SHADOWS",
            "HIGHLIGHTS",
            "CONTRAST",
            "DETAIL",
            "VIBRANCE",
            "SHARPEN",
            "STRENGTH",
        ];
        let numbers = match self {
            Improve::Off | Improve::Natural => {
                [0.5, 0.25, 0.55, 0.46, 0.45, 0.7, 1.15, 0.10, 0.08, 0.12, 1.2, 0.18, 0.15, 1.0]
            }
            Improve::Wow => [0.4, 0.55, 0.5, 0.50, 0.65, 0.65, 1.3, 0.16, 0.18, 0.30, 1.6, 0.45, 0.3, 1.0],
            Improve::Dark => [0.5, 0.0, 0.16, 0.40, 0.9, 0.36, 1.0, 0.12, 0.12, 0.15, 1.25, 0.12, 0.0, 1.0],
        };
        std::array::from_fn(|at| (names[at], numbers[at]))
    }

    /// The whole program. `strength`: 1 to 100.
    fn program(self, strength: i32) -> String {
        // (Windows may have the file with other ends of lines.)
        let text = TEXT.replace("\r\n", "\n");
        let (mut common, mut out) = ("", String::new());
        for part in text.split("\n//#").skip(1) {
            let (head, body) = part.split_once('\n').unwrap_or((part, ""));
            let words: Vec<&str> = head.split(' ').collect();
            match words.as_slice() {
                ["COMMON"] => common = body,
                ["PASS", name, binds, width, height] => {
                    out += &pass(name, binds, width, height);
                    out += common;
                    out += body;
                }
                ["BLUR", name, from, radius, along] => {
                    out += &pass(name, from, "256", "W");
                    out += &blur(from, radius, *along == "x");
                }
                ["LAST", binds] => {
                    out += &pass("", binds, "", "");
                    out += common;
                    out += body;
                }
                other => unreachable!("{other:?}"),
            }
        }
        for (name, number) in self.recipe() {
            let number = if name == "STRENGTH" { f64::from(strength) / 100.0 } else { number };
            out = out.replace(&format!("@{name}@"), &format!("{number:.4}"));
        }
        out
    }
}

/// The head of one pass. `name`: where it goes, empty: into the picture. `height` "W": as the width, in the shape of the picture.
fn pass(name: &str, binds: &str, width: &str, height: &str) -> String {
    let mut head = format!(
        "//!HOOK MAIN\n//!DESC ExoMotion: improve ({})\n",
        if name.is_empty() { "picture" } else { name }
    );
    for bind in binds.split(',') {
        head += &format!("//!BIND {bind}\n");
    }
    if !name.is_empty() {
        let height = if height == "W" { format!("{width} HOOKED.h * HOOKED.w /") } else { height.into() };
        head += &format!("//!SAVE {name}\n//!WIDTH {width}\n//!HEIGHT {height}\n//!COMPONENTS 4\n");
    }
    head
}

/// The mean of the points beside each other, as far as 2 · `radius`; every second one is enough for what is smooth anyway.
fn blur(from: &str, radius: &str, across: bool) -> String {
    let step = if across { "vec2(2.0 * float(i), 0.0)" } else { "vec2(0.0, 2.0 * float(i))" };
    format!(
        "vec4 hook() {{\n    vec4 sum = vec4(0.0);\n    for (int i = -int({radius}); i <= int({radius}); i++) {{ sum += {from}_texOff({step}); }}\n    \
         return sum / (2.0 * {radius} + 1.0);\n}}\n"
    )
}

/// The file with it, as mpv wants it; empty: nothing is done.
pub fn file(how: Improve, strength: i32) -> String {
    if how == Improve::Off || strength <= 0 {
        return String::new();
    }
    // (mpv reads a file with the same name only once: each strength has one of its own, in steps so that there are few.)
    let strength = (strength.clamp(1, 100) + 4) / 5 * 5;
    write(&format!("improve-{}-{strength}.glsl", how.name()), &how.program(strength))
}

/// Writes a program for the graphics card where the data lie, if it is not there yet, and gives its whole name.
pub fn write(name: &str, text: &str) -> String {
    let file: PathBuf = crate::settings::data(name).unwrap_or_else(|| std::env::temp_dir().join(name));
    if std::fs::read_to_string(&file).is_ok_and(|there| there == text) {
        return file.to_string_lossy().into_owned();
    }
    let folder = file.parent().unwrap_or(Path::new(""));
    match std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, text)) {
        Ok(()) => file.to_string_lossy().into_owned(),
        Err(err) => {
            eprintln!("exomotion: {}: {err}", file.display());
            String::new()
        }
    }
}

/// Several of them for `glsl-shaders`.
pub fn together(files: &[String]) -> String {
    let there: Vec<&str> = files.iter().map(String::as_str).filter(|file| !file.is_empty()).collect();
    there.join(if cfg!(windows) { ";" } else { ":" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_is_a_whole_program() {
        for how in &IMPROVES[1..] {
            let text = how.program(80);
            assert!(!text.contains('@') && !text.contains("//#"), "{}", how.name());
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            assert_eq!(text.matches('(').count(), text.matches(')').count());
            assert_eq!(text.matches("//!HOOK MAIN").count(), text.matches("vec4 hook()").count());
            // What is bound was made before.
            let mut made = vec!["HOOKED".to_string()];
            for line in text.lines() {
                if let Some(name) = line.strip_prefix("//!BIND ") {
                    assert!(made.iter().any(|one| one == name), "{name}");
                }
                made.extend(line.strip_prefix("//!SAVE ").map(String::from));
            }
            // (mpv takes no more than 64 passes.)
            assert!(made.len() < 40 && text.contains("0.8000), whole.a)"));
        }
        assert_ne!(Improve::Wow.program(50), Improve::Natural.program(50));
    }

    #[test]
    fn files_together() {
        assert_eq!(together(&[String::new(), "a".into()]), "a");
        assert_eq!(together(&["a".into(), "b".into()]).len(), 3);
        assert_eq!((file(Improve::Off, 80), file(Improve::Wow, 0)), (String::new(), String::new()));
    }
}
