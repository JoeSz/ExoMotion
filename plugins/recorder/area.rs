//! Choosing a part of the screen: everything becomes dark, and the part that is dragged with the mouse stays bright.
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, FrameRect, GetMonitorInfoW,
    InvalidateRect, MonitorFromPoint, SetBkMode, SetTextColor, TextOutW, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes,
    ShowWindow, TranslateMessage, IDC_CROSS, LWA_ALPHA, LWA_COLORKEY, MSG, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOW, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// Smaller ones are a click by mistake.
const SMALLEST: i32 = 32;
/// What has this colour is seen through.
const HOLE: COLORREF = 0x0003_0201;

/// In pixels of the whole desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub monitor: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Default)]
struct Dragging {
    /// Where the window begins on the desktop.
    left: i32,
    top: i32,
    from: Option<(i32, i32)>,
    to: (i32, i32),
    chosen: Option<Area>,
}

thread_local! {
    static NOW: RefCell<Dragging> = RefCell::default();
}

/// Left, top, right, bottom of two corners.
fn sorted((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> RECT {
    RECT { left: ax.min(bx), top: ay.min(by), right: ax.max(bx), bottom: ay.max(by) }
}

/// The part that lies on the screen where it was begun: only one screen can be recorded.
fn on_one_screen(from: (i32, i32), to: (i32, i32)) -> Option<Area> {
    // SAFETY: plain calls; `info` is as large as it says.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: from.0, y: from.1 }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let (all, wanted) = (info.rcMonitor, sorted(from, to));
        let (x, y) = (wanted.left.max(all.left), wanted.top.max(all.top));
        // (Only even numbers can be packed.)
        let (width, height) =
            ((wanted.right.min(all.right) - x) & !1, (wanted.bottom.min(all.bottom) - y) & !1);
        let large = width >= SMALLEST && height >= SMALLEST;
        large.then_some(Area { monitor: monitor as u64, x, y, width, height })
    }
}

unsafe fn paint(window: HWND) {
    // SAFETY: called for WM_PAINT; every brush that is made is deleted again.
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let canvas = BeginPaint(window, &mut paint);
        let fill = |area: &RECT, colour| {
            let brush = CreateSolidBrush(colour);
            FillRect(canvas, area, brush);
            DeleteObject(brush);
        };
        let everything = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        };
        fill(&everything, 0);
        let (from, to) = NOW.with_borrow(|now| (now.from, now.to));
        if let Some(from) = from {
            let area = sorted(from, to);
            fill(&area, HOLE);
            let white = CreateSolidBrush(0x00FF_FFFF);
            FrameRect(canvas, &area, white);
            DeleteObject(white);
            let text: Vec<u16> =
                format!("{} × {}", area.right - area.left, area.bottom - area.top).encode_utf16().collect();
            SetBkMode(canvas, TRANSPARENT as i32);
            SetTextColor(canvas, 0x00FF_FFFF);
            TextOutW(canvas, area.left, (area.top - 22).max(2), text.as_ptr(), text.len() as i32);
        }
        EndPaint(window, &paint);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    let place = ((long & 0xFFFF) as i16 as i32, (long >> 16 & 0xFFFF) as i16 as i32);
    // SAFETY: plain calls for the window that got this message.
    unsafe {
        match message {
            WM_LBUTTONDOWN => {
                NOW.with_borrow_mut(|now| (now.from, now.to) = (Some(place), place));
                SetCapture(window);
                0
            }
            WM_MOUSEMOVE => {
                if NOW.with_borrow_mut(|now| {
                    std::mem::replace(&mut now.to, place) != place && now.from.is_some()
                }) {
                    InvalidateRect(window, std::ptr::null(), 0);
                }
                0
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                NOW.with_borrow_mut(|now| {
                    let on_desktop = |(x, y): (i32, i32)| (x + now.left, y + now.top);
                    now.chosen = now.from.and_then(|from| on_one_screen(on_desktop(from), on_desktop(place)));
                });
                DestroyWindow(window);
                0
            }
            WM_RBUTTONDOWN => {
                DestroyWindow(window);
                0
            }
            WM_KEYDOWN if wide == VK_ESCAPE as usize => {
                DestroyWindow(window);
                0
            }
            WM_PAINT => {
                paint(window);
                0
            }
            // (Everything is painted anyway: without this it does not flicker.)
            WM_ERASEBKGND => 1,
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, wide, long),
        }
    }
}

fn choose_here() -> Option<Area> {
    let class: Vec<u16> = "ExoMotionArea\0".encode_utf16().collect();
    // SAFETY: a window of this thread with the function above; it is gone when the loop ends.
    unsafe {
        let program = GetModuleHandleW(std::ptr::null());
        let mut kind: WNDCLASSW = std::mem::zeroed();
        kind.lpfnWndProc = Some(on_message);
        kind.hInstance = program;
        kind.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_CROSS);
        kind.lpszClassName = class.as_ptr();
        // (The second time it is there already.)
        RegisterClassW(&kind);
        let [left, top, width, height] =
            [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
                .map(|what| GetSystemMetrics(what));
        NOW.set(Dragging { left, top, ..Dragging::default() });
        let none = std::ptr::null_mut();
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            none,
            none,
            program,
            std::ptr::null(),
        );
        if window.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(window, HOLE, 130, LWA_ALPHA | LWA_COLORKEY);
        ShowWindow(window, SW_SHOW);
        SetForegroundWindow(window);
        SetFocus(window);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    NOW.take().chosen
}

/// Waits until the user has chosen. `None`: nothing was chosen.
pub fn choose() -> Option<Area> {
    std::thread::spawn(choose_here).join().ok().flatten()
}
