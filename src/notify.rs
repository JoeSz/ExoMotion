//! A message of the desktop: a new song, or something is ready. It never waits for an answer.

/// `icon`: the number of the icon of the program (`ICONS` in src/settings.rs).
#[cfg(target_os = "linux")]
pub fn show(title: &str, text: &str, _icon: usize, _window: &slint::Window) {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};
    use zbus::zvariant::Value;
    /// The next one takes the place of the last one.
    static LAST: AtomicU32 = AtomicU32::new(0);
    // (The text may be read as HTML there.)
    let safe = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (title, text) = (title.to_string(), safe(text));
    std::thread::spawn(move || {
        let send = || -> zbus::Result<u32> {
            let hints: HashMap<&str, Value<'_>> = HashMap::from([
                ("desktop-entry", Value::from("exomotion")),
                ("transient", Value::from(true)),
            ]);
            let words =
                ("ExoMotion", LAST.load(Ordering::Relaxed), "exomotion", title.as_str(), text.as_str());
            let (name, last, icon, title, text) = words;
            let place = Some("org.freedesktop.Notifications");
            zbus::blocking::Connection::session()?
                .call_method(
                    place,
                    "/org/freedesktop/Notifications",
                    place,
                    "Notify",
                    &(name, last, icon, title, text, Vec::<&str>::new(), hints, 5000_i32),
                )?
                .body()
                .deserialize()
        };
        match send() {
            Ok(number) => LAST.store(number, Ordering::Relaxed),
            Err(err) => eprintln!("exomotion: message of the desktop: {err}"),
        }
    });
}

/// (An icon of its own in the corner for some seconds: that is how Windows does it for programs that are not installed.)
#[cfg(windows)]
pub fn show(title: &str, text: &str, icon: usize, window: &slint::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER, NIM_ADD, NIM_DELETE,
        NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::LoadIconW;
    /// Only to know it again.
    const NUMBER: u32 = 77;
    let handle = window.window_handle();
    let Ok(RawWindowHandle::Win32(handle)) = handle.window_handle().map(|handle| handle.as_raw()) else {
        return;
    };
    let owner = handle.hwnd.get();
    fn put(into: &mut [u16], text: &str) {
        let room = into.len() - 1;
        for (to, letter) in into.iter_mut().zip(text.encode_utf16().take(room)) {
            *to = letter;
        }
    }
    // SAFETY: a structure of numbers; its size says which version it is. The icon comes from this program.
    unsafe {
        let mut about: NOTIFYICONDATAW = std::mem::zeroed();
        about.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        about.hWnd = owner as _;
        about.uID = NUMBER;
        Shell_NotifyIconW(NIM_DELETE, &about);
        about.uFlags = NIF_ICON | NIF_INFO | NIF_TIP;
        about.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), (icon + 1) as *const u16);
        about.hBalloonIcon = about.hIcon;
        about.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        put(&mut about.szTip, "ExoMotion");
        put(&mut about.szInfoTitle, title);
        // (Without a text Windows shows nothing.)
        put(&mut about.szInfo, if text.is_empty() { "ExoMotion" } else { text });
        Shell_NotifyIconW(NIM_ADD, &about);
    }
    slint::Timer::single_shot(std::time::Duration::from_secs(8), move || {
        // SAFETY: as above.
        unsafe {
            let mut about: NOTIFYICONDATAW = std::mem::zeroed();
            about.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            about.hWnd = owner as _;
            about.uID = NUMBER;
            Shell_NotifyIconW(NIM_DELETE, &about);
        }
    });
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn show(_title: &str, _text: &str, _icon: usize, _window: &slint::Window) {}
