//! Against noise in the picture: a small program for the graphics card (mpv calls that a user shader). So it costs the processor nothing, and
//! the pictures need not leave the card. Every point becomes the mean of those around it that look alike; edges stay.
use std::path::PathBuf;

/// `strength`: 1 to 100.
fn program(strength: i32) -> String {
    let part = f64::from(strength.clamp(1, 100)) / 100.0;
    // How different a point may be to count, and how far away.
    let (alike, far) = (0.012 + 0.1 * part, 1.0 + 1.6 * part);
    let pass = |plane: &str, values: &str, alike: f64| {
        format!(
            "//!HOOK {plane}\n//!BIND HOOKED\n//!DESC ExoMotion: noise ({plane})\nvec4 hook() {{\n    vec4 here = HOOKED_tex(HOOKED_pos);\n    \
             vec4 sum = here;\n    float weight = 1.0;\n    for (int y = -3; y <= 3; y++) {{\n        for (int x = -3; x <= 3; x++) {{\n            \
             if (x == 0 && y == 0) continue;\n            vec4 other = HOOKED_texOff(vec2(float(x), float(y)));\n            \
             float different = length(other.{values} - here.{values});\n            float near = float(x * x + y * y);\n            \
             float counts = exp(-near / {:.4} - different * different / {:.7});\n            sum += other * counts;\n            \
             weight += counts;\n        }}\n    }}\n    return sum / weight;\n}}\n\n",
            2.0 * far * far,
            2.0 * alike * alike
        )
    };
    // (Colours may be smoothed more: the eye sees them less sharp.)
    pass("LUMA", "x", alike) + &pass("CHROMA", "xy", alike * 1.6)
}

/// The file with it, as mpv wants it; empty: nothing is done.
pub fn file(strength: i32) -> String {
    if strength <= 0 {
        return String::new();
    }
    // mpv reads a file with the same name only once: each strength has a name of its own, in steps so that there are few.
    let strength = (strength.clamp(1, 100) + 4) / 5 * 5;
    let name = format!("noise-{strength}.glsl");
    let file: PathBuf = crate::settings::data(&name).unwrap_or_else(|| std::env::temp_dir().join(name));
    let folder = file.parent().unwrap_or(std::path::Path::new(""));
    let text = program(strength);
    if std::fs::read_to_string(&file).is_ok_and(|there| there == text) {
        return file.to_string_lossy().into_owned();
    }
    match std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, text)) {
        Ok(()) => file.to_string_lossy().into_owned(),
        Err(err) => {
            eprintln!("exomotion: {}: {err}", file.display());
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stronger_is_wider() {
        assert_eq!(file(0), "");
        let (weak, strong) = (program(1), program(100));
        assert!(weak.contains("//!HOOK LUMA") && weak.contains("//!HOOK CHROMA"), "{weak}");
        assert!(strong.contains("near / 13.5200") && weak != strong, "{strong}");
        assert_eq!(program(100), program(900));
        // As many brackets are closed as opened.
        assert_eq!(strong.matches('{').count(), strong.matches('}').count());
    }
}
