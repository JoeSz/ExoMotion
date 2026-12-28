//! X11: a key that also works when another program is in front. (Wayland leaves that to the desktop: there is none.)
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};
use x11rb::protocol::Event;

pub struct HotKey {
    ends: Arc<AtomicBool>,
}

/// "Ctrl+Shift+F9": what is held, and the number of the F key. Others would be missing in other programs.
fn parts(name: &str) -> Option<(ModMask, u32)> {
    let mut held = ModMask::from(0_u16);
    let mut rest = name;
    for (before, bit) in [("Ctrl+", ModMask::CONTROL), ("Shift+", ModMask::SHIFT), ("Alt+", ModMask::M1)] {
        if let Some(after) = rest.strip_prefix(before) {
            (rest, held) = (after, held | bit);
        }
    }
    let number: u32 = rest.strip_prefix('F')?.parse().ok()?;
    (held != ModMask::from(0_u16) && (1..=12).contains(&number)).then_some((held, number))
}

impl HotKey {
    /// `None`: this is no such key, or another program has it.
    pub fn start(name: &str, pressed: Sender<()>) -> Option<HotKey> {
        let (held, number) = parts(name)?;
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()) {
            return None;
        }
        let (x11, screen) = x11rb::connect(None).ok()?;
        let root = x11.setup().roots.get(screen)?.root;
        let (first, last) = (x11.setup().min_keycode, x11.setup().max_keycode);
        let keyboard = x11.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        // F1 is 0xFFBE.
        let wanted = 0xFFBE + number - 1;
        let each = usize::from(keyboard.keysyms_per_keycode).max(1);
        let place = keyboard.keysyms.chunks(each).position(|one| one.first() == Some(&wanted))?;
        let code = first + place as u8;
        // Also while Caps Lock or Num Lock are on.
        for lock in [ModMask::from(0_u16), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            let grab = x11.grab_key(false, root, held | lock, code, GrabMode::ASYNC, GrabMode::ASYNC);
            grab.ok()?.check().ok()?;
        }
        let ends = Arc::new(AtomicBool::new(false));
        let told = ends.clone();
        std::thread::spawn(move || {
            while !told.load(Ordering::Relaxed) {
                match x11.poll_for_event() {
                    Ok(Some(Event::KeyPress(_))) => {
                        // Now the keyboard belongs to this program until the key is let go: the window in front would never hear
                        // that Shift and Ctrl were let go. So it is given back at once.
                        let _ = x11.ungrab_keyboard(x11rb::CURRENT_TIME).map(|asked| asked.check());
                        if pressed.send(()).is_err() {
                            return;
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                    Err(_) => return,
                }
            }
        });
        Some(HotKey { ends })
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        self.ends.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_that_nobody_types() {
        assert_eq!(parts("Ctrl+Shift+F9"), Some((ModMask::CONTROL | ModMask::SHIFT, 9)));
        assert_eq!((parts("F9"), parts("Ctrl+K"), parts("Ctrl+F13")), (None, None, None));
    }
}
