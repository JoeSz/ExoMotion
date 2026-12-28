//! The camera: which ones there are, and its picture in a small window of its own that always lies in front. It is dragged with the
//! mouse, the wheel makes it larger, and what is seen on the screen is in the recording.
use crate::plan::{best_mode, camera_input, cameras, Source, TEST_CAMERA};
use crate::recording::{command, fitting};
use std::cell::RefCell;
use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS, HALFTONE, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowRect, PostMessageW, PostQuitMessage, RegisterClassW, SetWindowPos, HTCAPTION, HWND_TOPMOST, MSG,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// Of the pictures that ffmpeg gives.
const WIDTH: i32 = 640;
const HEIGHT: i32 = 360;
/// Between the window and the edge of what is recorded.
const EDGE: i32 = 24;
const NEW_PICTURE: u32 = WM_APP + 1;

/// All cameras: what ffmpeg calls them, and their names.
pub fn all(ffmpeg: &Path) -> Vec<(String, String)> {
    // (ffmpeg ends with an error when it only lists.)
    let told =
        command(ffmpeg).args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "x"]).output();
    let mut found = told.map(|told| cameras(&String::from_utf8_lossy(&told.stderr))).unwrap_or_default();
    // For trials on a computer without a camera.
    if std::env::var_os("EXOMOTION_TEST_CAMERA").is_some() {
        found.push((TEST_CAMERA.into(), "Test".into()));
    }
    found
}

/// The camera with the largest picture that is not larger than this.
pub fn source(ffmpeg: &Path, id: &str, most: (u32, u32)) -> Source {
    let name = format!("video={id}");
    let told = command(ffmpeg)
        .args(["-hide_banner", "-list_options", "true", "-f", "dshow", "-i", &name])
        .output()
        .map(|told| String::from_utf8_lossy(&told.stderr).into_owned());
    Source::Camera { id: id.into(), mode: best_mode(&told.unwrap_or_default(), most) }
}

struct Picture {
    pixels: Arc<Mutex<Vec<u8>>>,
    waiting: Arc<AtomicBool>,
}

thread_local! {
    static PICTURE: RefCell<Option<Picture>> = const { RefCell::new(None) };
}

pub struct Camera {
    pub id: String,
    /// (A HWND, but as a number it can go to another thread.)
    window: isize,
    child: Child,
    over: Arc<Mutex<Option<String>>>,
}

unsafe fn paint(window: HWND) {
    // SAFETY: called for WM_PAINT; the picture has as many bytes as the header tells.
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let canvas = BeginPaint(window, &mut paint);
        let mut area: RECT = std::mem::zeroed();
        GetClientRect(window, &mut area);
        let mut about: BITMAPINFO = std::mem::zeroed();
        about.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        // (Negative: the first line is the upper one.)
        (about.bmiHeader.biWidth, about.bmiHeader.biHeight) = (WIDTH, -HEIGHT);
        (about.bmiHeader.biPlanes, about.bmiHeader.biBitCount) = (1, 32);
        SetStretchBltMode(canvas, HALFTONE);
        PICTURE.with_borrow(|picture| {
            let Some(picture) = picture else { return };
            picture.waiting.store(false, Ordering::Relaxed);
            let pixels = picture.pixels.lock().unwrap_or_else(|err| err.into_inner());
            let (from, what) = (pixels.as_ptr().cast(), SRCCOPY);
            StretchDIBits(
                canvas,
                0,
                0,
                area.right,
                area.bottom,
                0,
                0,
                WIDTH,
                HEIGHT,
                from,
                &about,
                DIB_RGB_COLORS,
                what,
            );
        });
        EndPaint(window, &paint);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    // SAFETY: plain calls for the window that got this message.
    unsafe {
        match message {
            // Everywhere it is taken as by a title: so Windows moves it.
            WM_NCHITTEST => HTCAPTION as LRESULT,
            WM_MOUSEWHEEL => {
                let mut now: RECT = std::mem::zeroed();
                GetWindowRect(window, &mut now);
                let larger = (wide >> 16) as i16 > 0;
                let old = now.right - now.left;
                let width = (if larger { old * 11 / 10 } else { old * 10 / 11 }).clamp(160, 1280);
                let height = width * HEIGHT / WIDTH;
                // The middle stays where it is.
                let (x, y) = ((now.left + now.right - width) / 2, (now.top + now.bottom - height) / 2);
                SetWindowPos(window, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
                InvalidateRect(window, std::ptr::null(), 0);
                0
            }
            NEW_PICTURE => {
                InvalidateRect(window, std::ptr::null(), 0);
                0
            }
            WM_PAINT => {
                paint(window);
                0
            }
            WM_ERASEBKGND => 1,
            WM_CLOSE => {
                DestroyWindow(window);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, wide, long),
        }
    }
}

/// Reads the pictures until ffmpeg ends.
fn read(mut from: ChildStdout, window: isize, pixels: &Mutex<Vec<u8>>, waiting: &AtomicBool) {
    let mut next = vec![0; (WIDTH * HEIGHT * 4) as usize];
    while from.read_exact(&mut next).is_ok() {
        std::mem::swap(&mut *pixels.lock().unwrap_or_else(|err| err.into_inner()), &mut next);
        if !waiting.swap(true, Ordering::Relaxed) {
            // SAFETY: a message to our window; it does nothing when that is gone.
            unsafe { PostMessageW(window as HWND, NEW_PICTURE, 0, 0) };
        }
    }
}

/// The window, in a thread of its own.
fn open_window(picture: Picture) -> Option<isize> {
    let (send, ready) = channel();
    std::thread::spawn(move || {
        let class: Vec<u16> = "ExoMotionCamera\0".encode_utf16().collect();
        PICTURE.set(Some(picture));
        // SAFETY: a window of this thread with the function above; it is gone when the loop ends.
        unsafe {
            let program = GetModuleHandleW(std::ptr::null());
            let mut kind: WNDCLASSW = std::mem::zeroed();
            kind.lpfnWndProc = Some(on_message);
            kind.hInstance = program;
            kind.lpszClassName = class.as_ptr();
            // (The second time it is there already.)
            RegisterClassW(&kind);
            let (style, none) = (WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, std::ptr::null_mut());
            let name = class.as_ptr();
            let data = std::ptr::null();
            let window = CreateWindowExW(style, name, name, WS_POPUP, 0, 0, 1, 1, none, none, program, data);
            let _ = send.send((!window.is_null()).then_some(window as isize));
            if window.is_null() {
                return;
            }
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    });
    ready.recv().ok()?
}

impl Camera {
    /// `inside`: x, y, width and height of what is recorded; it begins in the lower right corner of that.
    pub fn show(ffmpeg: &Path, id: &str, inside: [i32; 4]) -> Result<Camera, String> {
        let input = fitting(ffmpeg, camera_input(&source(ffmpeg, id, (1280, 720))));
        let fit = format!(
            "fps=30,scale={WIDTH}:{HEIGHT}:force_original_aspect_ratio=increase,crop={WIDTH}:{HEIGHT},format=bgra"
        );
        let mut child = command(ffmpeg)
            .args(["-hide_banner", "-nostats", "-loglevel", "error"])
            .args(input)
            .args(["-vf", &fit, "-f", "rawvideo", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| err.to_string())?;
        let (output, errors) = (child.stdout.take(), child.stderr.take());
        let pixels = Arc::new(Mutex::new(vec![0; (WIDTH * HEIGHT * 4) as usize]));
        let waiting = Arc::new(AtomicBool::new(false));
        let picture = Picture { pixels: pixels.clone(), waiting: waiting.clone() };
        let Some(window) = open_window(picture) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("no window".into());
        };
        let over = Arc::new(Mutex::new(None));
        let tell = over.clone();
        std::thread::spawn(move || {
            let reason = std::thread::spawn(move || {
                let mut text = Vec::new();
                errors.map(|mut errors| errors.read_to_end(&mut text));
                String::from_utf8_lossy(&text).trim().lines().last().unwrap_or("ffmpeg").to_string()
            });
            if let Some(output) = output {
                read(output, window, &pixels, &waiting);
            }
            *tell.lock().unwrap_or_else(|err| err.into_inner()) = Some(reason.join().unwrap_or_default());
        });
        let camera = Camera { id: id.into(), window, child, over };
        camera.place(inside);
        Ok(camera)
    }

    /// A quarter of the width, in the corner.
    pub fn place(&self, [x, y, width, height]: [i32; 4]) {
        let wide = (width / 4).clamp(160, 640);
        let high = wide * HEIGHT / WIDTH;
        let (left, top) = (x + width - wide - EDGE, y + height - high - EDGE);
        // SAFETY: a plain call; it does nothing when the window is gone.
        unsafe {
            let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(self.window as HWND, HWND_TOPMOST, left.max(x), top.max(y), wide, high, how)
        };
    }

    /// The reason, when the camera has ended by itself.
    pub fn over(&self) -> Option<String> {
        self.over.lock().unwrap_or_else(|err| err.into_inner()).clone()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // (Waits: afterwards the camera is free for others.)
        let _ = self.child.kill();
        let _ = self.child.wait();
        // SAFETY: a message to the thread of the window.
        unsafe { PostMessageW(self.window as HWND, WM_CLOSE, 0, 0) };
    }
}
