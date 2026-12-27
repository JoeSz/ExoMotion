//! Windows and macOS: mpv draws into the window of Slint before Slint draws its controls.
use super::Area;
use crate::mpv::Drawing;
use crate::player::Player;
use crate::MainWindow;
use slint::ComponentHandle;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn prepare() -> Result<(), String> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .select()
        .map_err(|err| err.to_string())
}

type Find<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn proc_address(context: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `context` is the reference in `begin`, which lives while mpv asks; `name` is a text.
    unsafe { (*context.cast::<Find>())(CStr::from_ptr(name)).cast_mut() }
}

/// For the thread of mpv that tells of a new picture.
struct Wake {
    window: slint::Weak<MainWindow>,
    asked: Arc<AtomicBool>,
}

unsafe extern "C" fn picture_ready(context: *mut c_void) {
    // SAFETY: the box made in `begin`, which is never freed.
    let wake = unsafe { &*context.cast::<Wake>() };
    if !wake.asked.swap(true, Ordering::Relaxed) {
        let window = wake.window.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = window.upgrade() {
                window.window().request_redraw();
            }
        });
    }
}

fn begin(player: &Player, find: Find, wake: Wake) -> Result<Drawing, String> {
    let mut find = find;
    let get = (proc_address as _, std::ptr::from_mut(&mut find).cast());
    let wake = Box::into_raw(Box::new(wake)).cast();
    // SAFETY: called while Slint sets up its drawing, so its context is current; `find` lives until the end of this
    // function, `wake` for ever.
    unsafe { Drawing::new(player.mpv(), get, None, (picture_ready, wake)) }
}

pub fn attach(window: &MainWindow, player: &Arc<Player>) -> Result<(), String> {
    let (player, weak) = (player.clone(), window.as_weak());
    let asked = Arc::new(AtomicBool::new(false));
    let mut drawing: Option<Drawing> = None;
    let on_draw = move |state, api: &slint::GraphicsAPI| match state {
        slint::RenderingState::RenderingSetup => {
            let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api else { return };
            let wake = Wake { window: weak.clone(), asked: asked.clone() };
            match begin(&player, get_proc_address, wake) {
                Ok(new) => {
                    drawing = Some(new);
                    player.can_draw();
                }
                Err(err) => eprintln!("exomotion: OpenGL for mpv: {err}"),
            }
        }
        slint::RenderingState::BeforeRendering => {
            if let (Some(drawing), Some(window)) = (&drawing, weak.upgrade()) {
                asked.store(false, Ordering::Relaxed);
                let size = window.window().size();
                // SAFETY: Slint has made its context current; its window is framebuffer 0.
                unsafe { drawing.draw(player.mpv(), 0, size.width as i32, size.height as i32) };
            }
        }
        slint::RenderingState::AfterRendering => {
            if let Some(drawing) = &drawing {
                drawing.shown(player.mpv());
            }
        }
        slint::RenderingState::RenderingTeardown => {
            if let Some(drawing) = drawing.take() {
                // SAFETY: Slint has made its context current once more.
                unsafe { drawing.end(player.mpv()) };
            }
        }
        _ => {}
    };
    window.window().set_rendering_notifier(on_draw).map_err(|err| err.to_string())
}

/// mpv draws over the whole window; what the bars cover is left free by it.
pub fn place(player: &Player, area: Area) {
    if area.window_height <= 0.0 {
        return;
    }
    let below = (area.window_height - area.y - area.height).max(0.0);
    player.mpv().set("video-margin-ratio-top", &(area.y / area.window_height).to_string());
    player.mpv().set("video-margin-ratio-bottom", &(below / area.window_height).to_string());
    let beside = (area.window_width - area.width).max(0.0);
    player.mpv().set("video-margin-ratio-right", &(beside / area.window_width.max(1.0)).to_string());
    // Subtitles may go into the black below a wide film, but not behind the bars of the window.
    let bars = area.y > 0.0 || below > 0.0;
    player.mpv().set("sub-use-margins", if bars { "no" } else { "yes" });
}

/// (It ends with the window, see `attach`.)
pub fn detach() {}

/// (Slint's own window leaves the numbers as they are.)
pub fn numbers_for_mpv() {}

/// (Slint colours its own widgets, see `use-colours` in ui/main.slint.)
pub fn set_colours(_choice: i32) -> Option<bool> {
    None
}

pub fn add_colours(_roles: &[[u32; 2]], _disabled: Option<u32>) {}

/// (There Slint tells it, `system-colours-changed` in ui/main.slint.)
pub fn on_system_change(_changed: extern "C" fn()) {}

/// The window in front of the others, also when it was minimized.
pub fn come_forward(window: &MainWindow) {
    window.window().set_minimized(false);
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = window.window().window_handle();
        if let Ok(RawWindowHandle::Win32(handle)) = handle.window_handle().map(|handle| handle.as_raw()) {
            // SAFETY: the window of this program, which is there.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(handle.hwnd.get() as *mut _)
            };
        }
    }
}

/// The window of the recorder is seen by the user, but it is not in the recording. (Windows 10 from 2020 on.)
#[cfg(windows)]
pub fn hide_from_recordings(window: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};
    let handle = window.window_handle();
    if let Ok(RawWindowHandle::Win32(handle)) = handle.window_handle().map(|handle| handle.as_raw()) {
        // SAFETY: a window of this program, which is there.
        unsafe { SetWindowDisplayAffinity(handle.hwnd.get() as *mut _, WDA_EXCLUDEFROMCAPTURE) };
    }
}
