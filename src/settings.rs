//! What the program remembers: `settings.toml` in the folder for settings of the user.
use crate::playlist::Repeat;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    /// The mode "Only the video".
    pub only_video: bool,
    pub volume: f64,
    /// The sound device by the name of mpv; empty: the one of the system.
    pub audio_device: String,
    /// Dolby Digital and DTS go to the amplifier as they are (optical or coaxial cable).
    pub passthrough: bool,
    /// Other sound with more than two channels becomes Dolby Digital for it.
    pub encode: bool,
    /// The other files of the folder come into the list.
    pub with_folder: bool,
    pub list_open: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            only_video: false,
            volume: 100.0,
            audio_device: String::new(),
            passthrough: false,
            encode: false,
            with_folder: true,
            list_open: false,
            shuffle: false,
            repeat: Repeat::Off,
        }
    }
}

fn path() -> Option<PathBuf> {
    // (For trials: not the settings of the user.)
    if let Some(path) = std::env::var_os("EXOMOTION_SETTINGS").filter(|path| !path.is_empty()) {
        return Some(path.into());
    }
    Some(directories::BaseDirs::new()?.config_dir().join("exomotion").join("settings.toml"))
}

/// Where the program keeps what was opened last.
pub fn recent() -> Option<PathBuf> {
    Some(path()?.with_file_name("recent.txt"))
}

impl Settings {
    /// Never fails: what cannot be read is as if it was not there.
    pub fn load() -> Settings {
        let Some(text) = path().and_then(|path| std::fs::read_to_string(path).ok()) else {
            return Settings::default();
        };
        toml::from_str(&text).unwrap_or_else(|err| {
            eprintln!("exomotion: settings: {err}");
            Settings::default()
        })
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        let write = || -> Result<(), String> {
            let text = toml::to_string(self).map_err(|err| err.to_string())?;
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
            }
            // First beside it, so that a full disk does not leave half a file.
            let new = path.with_extension("toml.new");
            std::fs::write(&new, text)
                .and_then(|()| std::fs::rename(&new, &path))
                .map_err(|err| err.to_string())
        };
        if let Err(err) = write() {
            eprintln!("exomotion: {}: {err}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_entries_do_no_harm() {
        let settings: Settings = toml::from_str("volume = 130.0\nfrom_a_newer_version = 1\n").unwrap();
        assert_eq!(settings, Settings { volume: 130.0, ..Settings::default() });
        let text = toml::to_string(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
    }
}
