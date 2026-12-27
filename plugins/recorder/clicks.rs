//! Shows where the mouse is clicked: a ring around it for a moment. It is a window that lets every click through, so it is in the
//! recording of a screen.
use std::cell::Cell;
use std::sync::mpsc::channel;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreatePolygonRgn, CreateSolidBrush, DeleteObject, SetWindowRgn, ALTERNATE, HRGN, RGN_DIFF,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
    PostThreadMessageW, RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    SetWindowsHookExW, ShowWindow, UnhookWindowsHookEx, HWND_TOPMOST, LWA_ALPHA, MSG, MSLLHOOKSTRUCT,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_QUIT, WM_RBUTTONDOWN, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Of the ring, in pixels.
const SIZE: i32 = 68;
/// Left free around it: in Wine a part that goes from edge to edge of the window is not shown.
const EDGE: i32 = 2;
const THICK: i32 = 7;
/// So long it is seen, in milliseconds.
const SHOWN: u32 = 350;

thread_local! {
    static RING: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
}

/// A round region in the middle of the ring.
fn round(radius: i32) -> HRGN {
    let corner = |number: i32| {
        let angle = f64::from(number) * std::f64::consts::TAU / 72.0;
        let along = |part: f64| SIZE / 2 + (f64::from(radius) * part).round() as i32;
        POINT { x: along(angle.cos()), y: along(angle.sin()) }
    };
    let corners: Vec<POINT> = (0..72).map(corner).collect();
    // SAFETY: as many corners as it is told.
    unsafe { CreatePolygonRgn(corners.as_ptr(), corners.len() as i32, ALTERNATE) }
}

pub struct Clicks {
    thread: u32,
}

unsafe extern "system" fn on_mouse(code: i32, wide: WPARAM, long: LPARAM) -> LRESULT {
    // SAFETY: Windows gives a MSLLHOOKSTRUCT when `code` is 0 or more; the ring is a window of this thread.
    unsafe {
        if code >= 0 && [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN].contains(&(wide as u32)) {
            let place = (*(long as *const MSLLHOOKSTRUCT)).pt;
            let ring = RING.get();
            let (x, y) = (place.x - SIZE / 2, place.y - SIZE / 2);
            SetWindowPos(ring, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetTimer(ring, 1, SHOWN, None);
        }
        CallNextHookEx(std::ptr::null_mut(), code, wide, long)
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    // SAFETY: plain calls for the window that got this message.
    unsafe {
        if message == WM_TIMER {
            KillTimer(window, 1);
            ShowWindow(window, SW_HIDE);
            return 0;
        }
        DefWindowProcW(window, message, wide, long)
    }
}

impl Clicks {
    pub fn show() -> Option<Clicks> {
        let (send, ready) = channel();
        std::thread::spawn(move || {
            let class: Vec<u16> = "ExoMotionClick\0".encode_utf16().collect();
            // SAFETY: the window and the hook belong to this thread and are gone when it ends.
            unsafe {
                let program = GetModuleHandleW(std::ptr::null());
                let mut kind: WNDCLASSW = std::mem::zeroed();
                kind.lpfnWndProc = Some(on_message);
                kind.hInstance = program;
                // (Yellow; Windows counts blue, green, red.)
                kind.hbrBackground = CreateSolidBrush(0x0000_D8FF);
                kind.lpszClassName = class.as_ptr();
                RegisterClassW(&kind);
                let none = std::ptr::null_mut();
                let style =
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
                let name = class.as_ptr();
                let ring = CreateWindowExW(
                    style,
                    name,
                    name,
                    WS_POPUP,
                    0,
                    0,
                    SIZE,
                    SIZE,
                    none,
                    none,
                    program,
                    std::ptr::null(),
                );
                let outer = round(SIZE / 2 - EDGE);
                let inner = round(SIZE / 2 - EDGE - THICK);
                CombineRgn(outer, outer, inner, RGN_DIFF);
                DeleteObject(inner);
                // (From now on the region belongs to Windows.)
                SetWindowRgn(ring, outer, 0);
                SetLayeredWindowAttributes(ring, 0, 210, LWA_ALPHA);
                RING.set(ring);
                let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), program, 0);
                let good = !ring.is_null() && !hook.is_null();
                let _ = send.send(good.then(|| GetCurrentThreadId()));
                if good {
                    let mut message: MSG = std::mem::zeroed();
                    while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                        DispatchMessageW(&message);
                    }
                }
                UnhookWindowsHookEx(hook);
                DestroyWindow(ring);
            }
        });
        Some(Clicks { thread: ready.recv().ok()?? })
    }
}

impl Drop for Clicks {
    fn drop(&mut self) {
        // SAFETY: a message to the thread above.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) };
    }
}
