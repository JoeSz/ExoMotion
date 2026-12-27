//! Windows: the screens and the windows that can be recorded.
use crate::plan::Source;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, TRUE};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    GWL_EXSTYLE, MONITORINFOF_PRIMARY, WS_EX_TOOLWINDOW,
};

pub struct Found {
    pub source: Source,
    /// Of a window: the program it belongs to.
    pub process: u32,
    /// Of a window its title; of a screen its size.
    pub name: String,
    pub main: bool,
}

unsafe extern "system" fn one_screen(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> i32 {
    // SAFETY: `list` is the one of `screens`, `info` is as large as it says.
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let area = info.rcMonitor;
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let source = Source::Screen { handle: monitor as u64, x: area.left, y: area.top, width, height };
            let main = info.dwFlags & MONITORINFOF_PRIMARY != 0;
            (*(list as *mut Vec<Found>)).push(Found {
                source,
                process: 0,
                name: format!("{width} × {height}"),
                main,
            });
        }
    }
    TRUE
}

/// The main one first.
pub fn screens() -> Vec<Found> {
    let mut list: Vec<Found> = Vec::new();
    // SAFETY: the list lives until the call returns.
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(one_screen), &raw mut list as LPARAM)
    };
    list.sort_by_key(|screen| !screen.main);
    list
}

unsafe extern "system" fn one_window(window: HWND, list: LPARAM) -> i32 {
    // SAFETY: `list` is what `windows` gives, the texts and numbers are as large as told.
    unsafe {
        let (not_of, list) = &mut *(list as *mut (u32, Vec<Found>));
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        // (Windows of the Store that are asleep are "visible" but cloaked.)
        let mut cloaked = 0_u32;
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        let seen = IsWindowVisible(window) != 0 && IsIconic(window) == 0;
        if !seen || cloaked != 0 || tool || process == *not_of {
            return TRUE;
        }
        let mut text = [0_u16; 512];
        let length = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32).max(0) as usize;
        let name = String::from_utf16_lossy(&text[..length]).trim().to_string();
        if !name.is_empty() && name != "Program Manager" {
            let source = Source::Window { handle: window as u64 };
            list.push(Found { source, process, name, main: false });
        }
    }
    TRUE
}

/// Those that belong to another process than this one (ExoMotion), the one in front first.
pub fn windows(not_of: u32) -> Vec<Found> {
    let mut list: (u32, Vec<Found>) = (not_of, Vec::new());
    // SAFETY: the list lives until the call returns.
    unsafe { EnumWindows(Some(one_window), &raw mut list as LPARAM) };
    list.1
}
