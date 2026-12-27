//! What a Chromecast and a television have in common.
use std::time::Duration;

/// A file as the device gets it.
#[derive(Clone, Debug, PartialEq)]
pub struct Show {
    pub url: String,
    /// "video/mp4"
    pub kind: String,
    pub title: String,
    /// So far in it begins; only for a file as it is.
    pub at: f64,
    /// 0: not told, because it is made while it plays.
    pub seconds: f64,
    /// Subtitles as WebVTT.
    pub subtitles: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Waits,
    Plays,
    Paused,
    /// The file is over.
    Ended,
    /// It could not play this.
    Refused,
    /// Somebody else stopped it or took it.
    Gone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub doing: Doing,
    pub position: f64,
    pub volume: f64,
    pub muted: bool,
}

pub trait Device {
    fn show(&mut self, show: &Show) -> Result<(), String>;
    fn pause(&mut self) -> Result<(), String>;
    fn go_on(&mut self) -> Result<(), String>;
    fn go_to(&mut self, position: f64) -> Result<(), String>;
    fn volume(&mut self, value: f64) -> Result<(), String>;
    fn mute(&mut self, on: bool) -> Result<(), String>;
    fn stop(&mut self) -> Result<(), String>;
    /// Hears for this long, and tells what it is doing.
    fn status(&mut self, long: Duration) -> Result<Status, String>;
}
