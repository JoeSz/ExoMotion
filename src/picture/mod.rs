//! Where the picture of mpv is in the window: always below the controls, drawn by the graphics card.
//!
//! Linux has the Qt window of Slint (native look), the other systems its own window with OpenGL. Both have the same
//! functions: `prepare` before the window is made, `numbers_for_mpv` before mpv starts, `attach` before the window is seen for the first time, `place`, and `detach` at the end.

#[cfg(target_os = "linux")]
mod qt;
#[cfg(target_os = "linux")]
pub use qt::{
    add_colours, attach, come_forward, detach, monitor, numbers_for_mpv, on_system_change, place, prepare,
    set_colours,
};

#[cfg(not(target_os = "linux"))]
mod gl;
#[cfg(windows)]
pub use gl::hide_from_recordings;
#[cfg(not(target_os = "linux"))]
pub use gl::{
    add_colours, attach, come_forward, detach, numbers_for_mpv, on_system_change, place, prepare, set_colours,
};

/// The part of the window that belongs to the picture, in logical pixels from the upper edge of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub y: f32,
    pub height: f32,
    /// From the left edge.
    pub width: f32,
    /// The whole window.
    pub window_width: f32,
    pub window_height: f32,
}

impl Area {
    /// How much of the window is below it.
    pub fn below(&self) -> f32 {
        (self.window_height - self.y - self.height).max(0.0)
    }

    /// Bars of the window are above or below it.
    pub fn has_bars(&self) -> bool {
        self.y > 0.0 || self.below() > 0.0
    }
}
