//! What ExoMotion and the plugin that plays on other devices tell each other: both are compiled with this file. (docs/plugins.md)
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// "chromecast" or "dlna"
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Play {
    /// The `id` of the device.
    pub device: String,
    pub ffmpeg: String,
    pub ffprobe: String,
    pub path: String,
    pub title: String,
    pub position: f64,
    /// Which sound track, from 0.
    pub audio: usize,
    /// Which subtitles inside the file, from 0.
    #[serde(default)]
    pub subtitle: Option<usize>,
    /// Or subtitles of their own file.
    #[serde(default)]
    pub subtitle_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Order {
    /// Some seconds; the devices are told as they are found.
    Search,
    Play(Play),
    Pause,
    GoOn,
    GoTo {
        position: f64,
    },
    /// From 0 to 1.
    Volume {
        value: f64,
    },
    Mute {
        on: bool,
    },
    Stop,
}

/// What the device gets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    AsItIs,
    /// Another container, or other sound; the picture is the same.
    Packed,
    /// The picture is packed again.
    Converted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Answer {
    /// All that are known until now.
    Devices {
        devices: Vec<Device>,
    },
    Searched,
    Begins {
        form: Form,
    },
    State {
        playing: bool,
        /// It waits for data.
        waits: bool,
        position: f64,
        volume: f64,
        muted: bool,
    },
    /// The file is over.
    Ended,
    /// It was told to stop, or somebody else took the device.
    Stopped,
    Failed {
        reason: String,
    },
}
