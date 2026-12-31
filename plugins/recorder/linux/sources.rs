//! Linux: the screens and the windows that can be recorded. X11 tells them; Wayland does not, there the desktop asks the user itself.
use crate::plan::Source;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, MapState, Window};
use x11rb::rust_connection::RustConnection;

pub struct Found {
    pub source: Source,
    /// Of a window: the program it belongs to.
    pub process: u32,
    /// Of a window its title; of a screen its size.
    pub name: String,
}

/// The connection and the window that is the whole desktop.
pub fn connect() -> Option<(RustConnection, Window)> {
    let (x11, screen) = x11rb::connect(None).ok()?;
    let root = x11.setup().roots.get(screen)?.root;
    Some((x11, root))
}

pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// What of a screen lies on the desktop, as (x, y, width, height). (A virtual screen may tell more than there is: ffmpeg would refuse all of it.)
fn on_desktop(one: (i32, i32, i32, i32), desktop: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
    let (left, top) = (one.0.max(0), one.1.max(0));
    let (right, bottom) = ((one.0 + one.2).min(desktop.0), (one.1 + one.3).min(desktop.1));
    (right - left > 1 && bottom - top > 1).then_some((left, top, right - left, bottom - top))
}

/// The main one first.
pub fn screens() -> Vec<Found> {
    if is_wayland() {
        return vec![Found { source: Source::Portal, process: 0, name: String::new() }];
    }
    let Some((x11, root)) = connect() else { return Vec::new() };
    let told = x11.randr_get_monitors(root, true).ok().and_then(|asked| asked.reply().ok());
    let mut all = told.map(|told| told.monitors).unwrap_or_default();
    all.sort_by_key(|one| !one.primary);
    let desktop = x11.get_geometry(root).ok().and_then(|asked| asked.reply().ok());
    let desktop = desktop.map_or((i32::MAX, i32::MAX), |all| (all.width.into(), all.height.into()));
    let found = all.into_iter().enumerate().filter_map(|(number, one)| {
        let told = (one.x.into(), one.y.into(), one.width.into(), one.height.into());
        let (x, y, width, height) = on_desktop(told, desktop)?;
        let source = Source::Screen { handle: number as u64 + 1, x, y, width, height };
        Some(Found { source, process: 0, name: format!("{width} × {height}") })
    });
    found.collect()
}

struct Asking<'a> {
    x11: &'a RustConnection,
}

impl Asking<'_> {
    fn atom(&self, name: &str) -> u32 {
        let told = self.x11.intern_atom(false, name.as_bytes()).ok().and_then(|asked| asked.reply().ok());
        told.map_or(0, |told| told.atom)
    }

    fn numbers(&self, window: Window, name: &str) -> Vec<u32> {
        let asked = self.x11.get_property(false, window, self.atom(name), AtomEnum::ANY, 0, 4096);
        let told = asked.ok().and_then(|asked| asked.reply().ok());
        told.and_then(|told| told.value32().map(Iterator::collect)).unwrap_or_default()
    }

    fn text(&self, window: Window, name: u32) -> String {
        let asked = self.x11.get_property(false, window, name, AtomEnum::ANY, 0, 1024);
        let told = asked.ok().and_then(|asked| asked.reply().ok());
        told.map(|told| String::from_utf8_lossy(&told.value).trim().to_string()).unwrap_or_default()
    }
}

/// Those that belong to another process than this one (ExoMotion), the one in front first.
pub fn windows(not_of: u32) -> Vec<Found> {
    if is_wayland() {
        return Vec::new();
    }
    let Some((x11, root)) = connect() else { return Vec::new() };
    let ask = Asking { x11: &x11 };
    let mut all = ask.numbers(root, "_NET_CLIENT_LIST_STACKING");
    if all.is_empty() {
        // (Nobody manages the windows: all that lie directly on the desktop.)
        let tree = x11.query_tree(root).ok().and_then(|asked| asked.reply().ok());
        all = tree.map(|tree| tree.children).unwrap_or_default();
    }
    let hidden = ask.atom("_NET_WM_STATE_HIDDEN");
    let others = ["_NET_WM_WINDOW_TYPE_DOCK", "_NET_WM_WINDOW_TYPE_DESKTOP"].map(|name| ask.atom(name));
    let one = |window: Window| {
        let process = ask.numbers(window, "_NET_WM_PID").first().copied().unwrap_or(0);
        let kinds = ask.numbers(window, "_NET_WM_WINDOW_TYPE");
        let seen = x11.get_window_attributes(window).ok()?.reply().ok()?.map_state == MapState::VIEWABLE;
        let away = ask.numbers(window, "_NET_WM_STATE").contains(&hidden);
        if !seen || away || kinds.iter().any(|kind| others.contains(kind)) || process == not_of {
            return None;
        }
        let mut name = ask.text(window, ask.atom("_NET_WM_NAME"));
        if name.is_empty() {
            name = ask.text(window, AtomEnum::WM_NAME.into());
        }
        let source = Source::Window { handle: window.into() };
        (!name.is_empty()).then_some(Found { source, process, name })
    };
    all.into_iter().rev().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_ends_where_the_desktop_ends() {
        let desktop = (3840, 1080);
        assert_eq!(on_desktop((1920, 0, 1920, 1080), desktop), Some((1920, 0, 1920, 1080)));
        assert_eq!(on_desktop((0, 0, 1280, 1024), (1300, 820)), Some((0, 0, 1280, 820)));
        assert_eq!(on_desktop((-10, 0, 100, 100), desktop), Some((0, 0, 90, 100)));
        assert_eq!(on_desktop((3840, 0, 1920, 1080), desktop), None);
    }
}
