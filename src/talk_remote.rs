//! What ExoMotion and the plugin for the remote control tell each other: both are compiled with this file. (docs/plugins.md)
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub chosen: bool,
}

/// What the page on the phone shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Empty: nothing is open.
    pub title: String,
    pub playing: bool,
    pub position: f64,
    /// 0: not known.
    pub duration: f64,
    /// In percent, up to 200.
    pub volume: f64,
    pub muted: bool,
    /// 1.0: as it was filmed.
    pub speed: f64,
    pub full_screen: bool,
    /// The name of the other device on which it is played.
    pub device: String,
    pub list: Vec<Choice>,
    pub audio: Vec<Choice>,
    pub subtitles: Vec<Choice>,
    /// Two letters.
    pub language: String,
}

/// What was pressed on the phone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Pressed {
    Toggle,
    Resume,
    Pause,
    Stop,
    Next,
    Previous,
    Mute,
    FullScreen,
    /// So many seconds forward or back.
    Jump {
        value: f64,
    },
    GoTo {
        value: f64,
    },
    Volume {
        value: f64,
    },
    Speed {
        value: f64,
    },
    Play {
        id: String,
    },
    Audio {
        id: String,
    },
    Subtitle {
        id: String,
    },
}

/// The ways in: the own page, and the languages of the apps that there are for other players.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ways {
    pub page: bool,
    pub kodi: bool,
    pub vlc: bool,
    pub mpd: bool,
    /// Its apps know no code.
    pub mpc: bool,
}

impl Default for Ways {
    fn default() -> Ways {
        // (The page is not offered on Windows, the owner, 2026-12-27.)
        Ways { page: !cfg!(windows), kodi: true, vlc: true, mpd: false, mpc: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Order {
    /// Empty `code`: everybody in the own network may. `port`: for the page.
    Start {
        port: u16,
        code: String,
        #[serde(default)]
        ways: Ways,
    },
    Stop,
    State(State),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Answer {
    /// The page is there; `picture`: the address with the code as a QR code, its rows of "0" and "1".
    Listens {
        address: String,
        picture: Vec<String>,
    },
    /// An app can be used now; `way`: "kodi", "vlc", "mpd" or "mpc".
    Opened {
        way: String,
        address: String,
        port: u16,
    },
    Failed {
        reason: String,
    },
    Pressed(Pressed),
}
