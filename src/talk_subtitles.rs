//! What ExoMotion and the plugin that looks for subtitles on the internet tell each other: both are compiled with this file. (docs/plugins.md)
use serde::{Deserialize, Serialize};

/// Subtitles that somebody has given to the service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subtitle {
    pub id: u64,
    /// Two letters.
    pub language: String,
    /// For which edition of the film they were made.
    pub release: String,
    pub downloads: u64,
    /// Made for a file with exactly the same content.
    pub exact: bool,
    /// With sounds for the deaf.
    pub hearing: bool,
    /// Translated by a machine.
    pub machine: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Order {
    /// First by the fingerprint of the file `path`, if there is one; if nothing fits it, by the `words`.
    Search {
        path: String,
        words: String,
        /// The best one first.
        languages: Vec<String>,
    },
    /// Beside the film `path`, or into the folder `instead`, if that cannot be.
    Take { id: u64, language: String, path: String, words: String, instead: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// This program was built without a key for the service.
    NoKey,
    /// Nothing more today.
    Limit,
    /// The service does not want this program, or this key.
    Refused,
    /// The service cannot be reached.
    Network,
    /// It has answered something that is no subtitles.
    Strange,
    /// The file cannot be written.
    Write,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Answer {
    Found {
        subtitles: Vec<Subtitle>,
    },
    Taken {
        path: String,
        /// So many more today.
        left: Option<i64>,
    },
    Failed {
        why: Why,
        reason: String,
    },
}
