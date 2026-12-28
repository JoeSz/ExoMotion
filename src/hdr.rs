//! Real HDR for a monitor that has it switched on. Our own window cannot give it out, only a window of mpv can: in full screen the picture
//! goes there (src/app/hdr.rs). Here: whether the monitor has HDR, and the names of the keys that are pressed in that window.
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    /// When the monitor has HDR switched on.
    #[default]
    Automatic,
    /// The user knows it better than the system tells.
    Always,
    Never,
}

pub const OUTPUTS: [Output; 3] = [Output::Automatic, Output::Always, Output::Never];

/// `gamma`: `video-params/gamma` of mpv.
pub fn is_hdr(gamma: &str) -> bool {
    matches!(gamma, "pq" | "hlg")
}

/// The name of the monitor for mpv, if HDR is switched on there (empty: it is, but which one it is, is not known).
/// Told a little later: on Linux another program has to be asked.
pub fn look(window: &slint::Window, always: bool) -> Receiver<Option<String>> {
    let (send, found) = channel();
    let monitor = system::monitor(window);
    std::thread::spawn(move || {
        let on = always || system::has_hdr(&monitor);
        let _ = send.send((on && system::can_show()).then_some(monitor));
    });
    found
}

#[cfg(windows)]
mod system {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };

    fn text(letters: &[u16]) -> String {
        let end = letters.iter().position(|letter| *letter == 0).unwrap_or(letters.len());
        String::from_utf16_lossy(&letters[..end])
    }

    pub fn can_show() -> bool {
        true
    }

    /// Such as "\\.\DISPLAY1".
    pub fn monitor(window: &slint::Window) -> String {
        let handle = window.window_handle();
        let Ok(RawWindowHandle::Win32(handle)) = handle.window_handle().map(|handle| handle.as_raw()) else {
            return String::new();
        };
        // SAFETY: a structure of numbers whose size is told.
        unsafe {
            let mut about: MONITORINFOEXW = std::mem::zeroed();
            about.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            let monitor = MonitorFromWindow(handle.hwnd.get() as _, MONITOR_DEFAULTTONEAREST);
            match GetMonitorInfoW(monitor, std::ptr::from_mut(&mut about).cast::<MONITORINFO>()) {
                0 => String::new(),
                _ => text(&about.szDevice),
            }
        }
    }

    pub fn has_hdr(monitor: &str) -> bool {
        let header = |kind, size: usize, path: &DISPLAYCONFIG_PATH_INFO, source: bool| {
            DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: kind,
                size: size as u32,
                adapterId: if source { path.sourceInfo.adapterId } else { path.targetInfo.adapterId },
                id: if source { path.sourceInfo.id } else { path.targetInfo.id },
            }
        };
        // SAFETY: the lists are as long as they are said to be; the structures begin with their kind and size.
        unsafe {
            let (mut paths, mut modes) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
                return false;
            }
            let mut path_list: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); paths as usize];
            let mut mode_list: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); modes as usize];
            let (all, some) = (path_list.as_mut_ptr(), mode_list.as_mut_ptr());
            if QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut paths,
                all,
                &mut modes,
                some,
                std::ptr::null_mut(),
            ) != 0
            {
                return false;
            }
            path_list.iter().take(paths as usize).any(|path| {
                let mut name: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
                name.header = header(
                    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    std::mem::size_of_val(&name),
                    path,
                    true,
                );
                if DisplayConfigGetDeviceInfo(&mut name.header) != 0
                    || text(&name.viewGdiDeviceName) != monitor
                {
                    return false;
                }
                let mut colour: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = std::mem::zeroed();
                let kind = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
                colour.header = header(kind, std::mem::size_of_val(&colour), path, false);
                // Bit 1: switched on; bit 2: only more colours, no HDR (Windows 11).
                DisplayConfigGetDeviceInfo(&mut colour.header) == 0 && colour.Anonymous.value & 0b110 == 0b010
            })
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    /// X11 has no HDR.
    pub fn can_show() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
            || std::env::var_os("EXOMOTION_TRY_HDR").is_some()
    }

    /// Such as "DP-1".
    pub fn monitor(_window: &slint::Window) -> String {
        crate::picture::monitor()
    }

    /// KDE tells it. (Elsewhere the user can choose "Always".)
    pub fn has_hdr(monitor: &str) -> bool {
        if std::env::var_os("EXOMOTION_TRY_HDR").is_some() {
            return true;
        }
        let told = std::process::Command::new("kscreen-doctor").arg("-o").output();
        told.is_ok_and(|told| super::has_hdr_in(&String::from_utf8_lossy(&told.stdout), monitor))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub fn can_show() -> bool {
        false
    }
    pub fn monitor(_window: &slint::Window) -> String {
        String::new()
    }
    pub fn has_hdr(_monitor: &str) -> bool {
        false
    }
}

/// What `kscreen-doctor -o` prints: "Output: 1 DP-1 …" and below it "HDR: enabled", with colours for the terminal in between.
/// Without a name (it is not known where the window is) only when all monitors have it.
#[cfg(any(target_os = "linux", test))]
fn has_hdr_in(told: &str, monitor: &str) -> bool {
    let mut plain = String::new();
    let mut letters = told.chars();
    while let Some(letter) = letters.next() {
        if letter == '\u{1b}' {
            letters.by_ref().find(char::is_ascii_alphabetic);
        } else {
            plain.push(letter);
        }
    }
    let mut found = Vec::new();
    for part in plain.split("Output:").skip(1) {
        let words: Vec<&str> = part.split_whitespace().collect();
        if words.contains(&"disabled") && !words.contains(&"enabled") {
            continue;
        }
        let on = words.windows(2).any(|pair| pair[0] == "HDR:" && pair[1].starts_with("enabled"));
        found.push((words.get(1).copied().unwrap_or_default(), on));
    }
    match found.iter().find(|(name, _)| *name == monitor) {
        Some((_, on)) => *on,
        None => monitor.is_empty() && !found.is_empty() && found.iter().all(|(_, on)| *on),
    }
}

/// "Ctrl+Shift+RIGHT" of mpv → "Ctrl+Shift+Right" of src/keys.rs.
pub fn key(told: &str) -> Option<String> {
    let (mut control, mut shift, mut alt, mut rest) = (false, false, false, told);
    loop {
        let (held, name) = if let Some(after) = rest.strip_prefix("Ctrl+") {
            (&mut control, after)
        } else if let Some(after) = rest.strip_prefix("Shift+") {
            (&mut shift, after)
        } else if let Some(after) = rest.strip_prefix("Alt+") {
            (&mut alt, after)
        } else {
            break;
        };
        // ("Ctrl++" is the plus.)
        if name.is_empty() {
            break;
        }
        (*held, rest) = (true, name);
    }
    const NAMES: [(&str, &str); 19] = [
        ("SPACE", "Space"),
        ("LEFT", "Left"),
        ("RIGHT", "Right"),
        ("UP", "Up"),
        ("DOWN", "Down"),
        ("ESC", "Esc"),
        ("ENTER", "Enter"),
        ("KP_ENTER", "Enter"),
        ("TAB", "Tab"),
        ("BS", "Backspace"),
        ("DEL", "Delete"),
        ("INS", "Insert"),
        ("HOME", "Home"),
        ("END", "End"),
        ("PGUP", "PageUp"),
        ("PGDWN", "PageDown"),
        ("SHARP", "#"),
        ("PLUS", "+"),
        ("KP_ADD", "+"),
    ];
    let key = if let Some((_, name)) = NAMES.iter().find(|(name, _)| *name == rest) {
        (*name).to_string()
    } else if rest
        .strip_prefix('F')
        .is_some_and(|number| number.parse().is_ok_and(|number: u8| (1..=12).contains(&number)))
    {
        rest.to_string()
    } else {
        let mut letters = rest.chars();
        let letter = letters.next().filter(|_| letters.next().is_none())?;
        // (A capital letter is the one with Shift.)
        shift = letter.is_alphabetic() && (shift || letter.is_uppercase());
        letter.to_uppercase().collect()
    };
    let parts = [(control, "Ctrl+"), (shift, "Shift+"), (alt, "Alt+")];
    Some(parts.into_iter().filter(|(held, _)| *held).map(|(_, name)| name).collect::<String>() + &key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_mpv() {
        for (told, wanted) in [
            ("SPACE", "Space"),
            ("f", "F"),
            ("N", "Shift+N"),
            ("Ctrl+Alt+RIGHT", "Ctrl+Alt+Right"),
            ("Shift+LEFT", "Shift+Left"),
            ("Ctrl+N", "Ctrl+Shift+N"),
            ("Ctrl++", "Ctrl++"),
            ("F11", "F11"),
            ("ü", "Ü"),
            ("+", "+"),
        ] {
            assert_eq!(key(told).as_deref(), Some(wanted), "{told}");
        }
        assert_eq!((key("MOUSE_MOVE"), key("F99"), key("")), (None, None, None));
    }

    #[test]
    fn monitors_of_kde() {
        let told = "\u{1b}[01;32mOutput: \u{1b}[0;0m1 DP-1 a-b\n\tenabled\n\tHDR: enabled\n\tWide Color Gamut: enabled\n\
                    \u{1b}[01;32mOutput: \u{1b}[0;0m2 HDMI-A-1 c-d\n\tenabled\n\tHDR: disabled\n";
        assert!(
            has_hdr_in(told, "DP-1")
                && !has_hdr_in(told, "HDMI-A-1")
                && !has_hdr_in(told, "")
                && !has_hdr_in("", "")
        );
        assert!(has_hdr_in("Output: 1 eDP-1\n enabled\n HDR: enabled", ""));
        assert!(!has_hdr_in("Output: 1 eDP-1\n enabled\n HDR: incapable", "eDP-1"));
    }
}
