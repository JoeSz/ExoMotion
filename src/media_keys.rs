//! The media keys of keyboards and headphones, and the media panel of the desktop. Linux: MPRIS (D-Bus), Windows: the
//! media controls of the system. They need no focus: the desktop knows which player is the one of now.

#[cfg(target_os = "linux")]
mod mpris;
#[cfg(target_os = "linux")]
pub use mpris::MediaKeys;

#[cfg(windows)]
mod smtc;
#[cfg(windows)]
pub use smtc::MediaKeys;

/// What the desktop asks for. (Windows has fewer wishes than MPRIS.)
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    /// Seconds from here.
    Jump(f64),
    GoTo(f64),
    /// 1.0 is 100 %.
    Volume(f64),
    Open(Vec<String>),
    Show,
    Quit,
}

/// What the desktop shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    pub loaded: bool,
    pub paused: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// In seconds; 0: not known.
    pub duration: f64,
    pub position: f64,
    pub volume: f64,
    pub can_next: bool,
    pub can_previous: bool,
}

/// (Nothing yet.)
#[cfg(not(any(target_os = "linux", windows)))]
pub struct MediaKeys;

#[cfg(not(any(target_os = "linux", windows)))]
impl MediaKeys {
    pub fn start(
        _window: &slint::Window,
        _orders: std::sync::mpsc::Sender<Order>,
    ) -> Result<MediaKeys, String> {
        Ok(MediaKeys)
    }

    pub fn show(&mut self, _now: &Playing) {}
}
