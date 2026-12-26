//! Windows: a key that also works when another program is in front.
use std::sync::mpsc::{channel, Sender};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_F1,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetMessageW, PostThreadMessageW, HWND_MESSAGE, MSG, WM_HOTKEY, WM_QUIT,
};

pub struct HotKey {
    thread: u32,
}

/// "Ctrl+Shift+F9" for Windows. Only F keys with Ctrl, Shift or Alt: others would be missing in other programs.
fn parts(name: &str) -> Option<(u32, u32)> {
    let mut held = 0;
    let mut rest = name;
    for (before, bit) in [("Ctrl+", MOD_CONTROL), ("Shift+", MOD_SHIFT), ("Alt+", MOD_ALT)] {
        if let Some(after) = rest.strip_prefix(before) {
            (rest, held) = (after, held | bit);
        }
    }
    let number: u32 = rest.strip_prefix('F')?.parse().ok()?;
    (held != 0 && (1..=12).contains(&number)).then(|| (held, u32::from(VK_F1) + number - 1))
}

impl HotKey {
    /// `None`: this is no such key, or another program has it.
    pub fn start(name: &str, pressed: Sender<()>) -> Option<HotKey> {
        let (held, key) = parts(name)?;
        let (send, ready) = channel();
        std::thread::spawn(move || {
            // SAFETY: plain calls with a window of this thread, which nobody sees. (Without one Wine breaks down.)
            unsafe {
                let none = std::ptr::null_mut();
                let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
                let window = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    class.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    none,
                    none,
                    none,
                );
                let good = !window.is_null() && RegisterHotKey(window, 1, held | MOD_NOREPEAT, key) != 0;
                let _ = send.send(good.then(|| GetCurrentThreadId()));
                if !good {
                    DestroyWindow(window);
                    return;
                }
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                    if message.message == WM_HOTKEY && pressed.send(()).is_err() {
                        break;
                    }
                }
                UnregisterHotKey(window, 1);
                DestroyWindow(window);
            }
        });
        Some(HotKey { thread: ready.recv().ok()?? })
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: a message to the thread above.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_f_keys_with_something_held() {
        assert_eq!(parts("Ctrl+Shift+F9"), Some((MOD_CONTROL | MOD_SHIFT, u32::from(VK_F1) + 8)));
        assert_eq!((parts("F9"), parts("Ctrl+A"), parts("Alt+F13")), (None, None, None));
    }
}
