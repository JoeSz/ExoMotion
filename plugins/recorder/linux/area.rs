//! Choosing a part of the screen (X11): a photo of the desktop, darkened, lies over everything, and the part that is dragged with the mouse
//! is bright.
use crate::plan::Source;
use crate::sources::{connect, screens};
use x11rb::connection::{Connection, RequestConnection as _};
use x11rb::protocol::xproto::{
    ButtonPressEvent, ConnectionExt as _, CreateGCAux, CreateWindowAux, Cursor, EventMask, Gcontext,
    GrabMode, ImageFormat, Pixmap, Rectangle, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// `monitor`: the number of the screen, as in `sources::screens`.
pub struct Area {
    pub monitor: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Smaller is a mistake with the mouse.
const LEAST: i32 = 16;
const ESCAPE: u32 = 0xFF1B;

/// The rectangle between two places, cut to this screen. `None`: too small.
fn between((ax, ay): (i32, i32), (bx, by): (i32, i32), screen: [i32; 4]) -> Option<[i32; 4]> {
    let [left, top, width, height] = screen;
    let (x, y) = (ax.min(bx).max(left), ay.min(by).max(top));
    let (right, bottom) = (ax.max(bx).min(left + width), ay.max(by).min(top + height));
    // (Only even numbers can be packed.)
    let (width, height) = ((right - x) & !1, (bottom - y) & !1);
    (width >= LEAST && height >= LEAST).then_some([x, y, width, height])
}

struct Overlay<'a> {
    x11: &'a RustConnection,
    window: Window,
    bright: Pixmap,
    dark: Pixmap,
    plain: Gcontext,
    size: (u16, u16),
}

/// Its number, and its place and size.
type Screen = (u64, [i32; 4]);
type Tried<T> = Result<T, Box<dyn std::error::Error>>;

impl Overlay<'_> {
    fn draw(&self, before: Option<[i32; 4]>, now: Option<[i32; 4]>) -> Tried<()> {
        let copy = |from: Pixmap, [x, y, width, height]: [i32; 4]| {
            let (x, y) = (x as i16, y as i16);
            self.x11.copy_area(from, self.window, self.plain, x, y, x, y, width as u16, height as u16)
        };
        if let Some([x, y, width, height]) = before {
            copy(self.dark, [(x - 2).max(0), (y - 2).max(0), width + 4, height + 4])?;
        }
        if let Some([x, y, width, height]) = now {
            copy(self.bright, [x, y, width, height])?;
            let frame =
                Rectangle { x: x as i16, y: y as i16, width: width as u16 - 1, height: height as u16 - 1 };
            self.x11.poly_rectangle(self.window, self.plain, &[frame])?;
        }
        self.x11.flush()?;
        Ok(())
    }

    fn whole(&self) -> [i32; 4] {
        [0, 0, self.size.0.into(), self.size.1.into()]
    }
}

/// Puts the picture there in pieces: a request has a largest size.
fn put(
    x11: &RustConnection,
    to: Pixmap,
    gc: Gcontext,
    (width, height): (u16, u16),
    depth: u8,
    data: &[u8],
) -> Tried<()> {
    let line = usize::from(width) * 4;
    let lines = ((x11.maximum_request_bytes() - 64) / line).clamp(1, usize::from(height));
    for (number, part) in data.chunks(line * lines).enumerate() {
        let y = (number * lines) as i16;
        x11.put_image(
            ImageFormat::Z_PIXMAP,
            to,
            gc,
            width,
            (part.len() / line) as u16,
            0,
            y,
            0,
            depth,
            part,
        )?;
    }
    Ok(())
}

fn cross(x11: &RustConnection) -> Tried<Cursor> {
    let (font, cursor) = (x11.generate_id()?, x11.generate_id()?);
    x11.open_font(font, b"cursor")?;
    // 34: the cross.
    x11.create_glyph_cursor(cursor, font, font, 34, 35, 0, 0, 0, 65535, 65535, 65535)?;
    x11.close_font(font)?;
    Ok(cursor)
}

fn choose_here() -> Tried<Option<Area>> {
    let (x11, root) = connect().ok_or("no X11")?;
    let screen = x11.setup().roots.iter().find(|one| one.root == root).ok_or("no screen")?;
    let (size, depth) = ((screen.width_in_pixels, screen.height_in_pixels), screen.root_depth);
    let photo = x11.get_image(ImageFormat::Z_PIXMAP, root, 0, 0, size.0, size.1, !0)?.reply()?;
    if photo.data.len() != usize::from(size.0) * usize::from(size.1) * 4 {
        return Err("a screen without 24 bits of colour".into());
    }
    let darker: Vec<u8> = photo.data.iter().map(|value| value / 5 * 2).collect();
    let (window, bright, dark, plain) =
        (x11.generate_id()?, x11.generate_id()?, x11.generate_id()?, x11.generate_id()?);
    x11.create_pixmap(depth, bright, root, size.0, size.1)?;
    x11.create_pixmap(depth, dark, root, size.0, size.1)?;
    x11.create_gc(plain, bright, &CreateGCAux::new().foreground(screen.white_pixel).graphics_exposures(0))?;
    put(&x11, bright, plain, size, depth, &photo.data)?;
    put(&x11, dark, plain, size, depth, &darker)?;
    let events = EventMask::EXPOSURE
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::POINTER_MOTION
        | EventMask::KEY_PRESS;
    let how = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixmap(dark)
        .cursor(cross(&x11)?)
        .event_mask(events);
    x11.create_window(depth, window, root, 0, 0, size.0, size.1, 0, WindowClass::INPUT_OUTPUT, 0, &how)?;
    x11.map_window(window)?;
    x11.sync()?;
    let keyboard = x11.get_keyboard_mapping(8, 248)?.reply()?;
    let is_escape = |code: u8| {
        let each = usize::from(keyboard.keysyms_per_keycode);
        keyboard.keysyms.get(usize::from(code.saturating_sub(8)) * each) == Some(&ESCAPE)
    };
    // (Both may be refused when another program holds them: then Esc or the edge of the window has to do.)
    let _ = x11.grab_keyboard(true, window, 0_u32, GrabMode::ASYNC, GrabMode::ASYNC)?.reply();
    let overlay = Overlay { x11: &x11, window, bright, dark, plain, size };
    let all: Vec<Screen> = screens()
        .into_iter()
        .filter_map(|found| match found.source {
            Source::Screen { handle, x, y, width, height } => Some((handle, [x, y, width, height])),
            _ => None,
        })
        .collect();
    let on = |(x, y): (i32, i32)| {
        let inside = |[left, top, width, height]: [i32; 4]| {
            (left..left + width).contains(&x) && (top..top + height).contains(&y)
        };
        all.iter().find(|(_, place)| inside(*place)).copied()
    };
    let at = |event: &ButtonPressEvent| (i32::from(event.root_x), i32::from(event.root_y));
    let mut from: Option<((i32, i32), Screen)> = None;
    let mut now = None;
    loop {
        match x11.wait_for_event()? {
            Event::Expose(_) => {
                let whole = overlay.whole();
                x11.copy_area(dark, window, plain, 0, 0, 0, 0, whole[2] as u16, whole[3] as u16)?;
                overlay.draw(None, now)?;
            }
            Event::KeyPress(event) if is_escape(event.detail) => return Ok(None),
            // The right button gives it up.
            Event::ButtonPress(event) if event.detail == 3 => return Ok(None),
            Event::ButtonPress(event) if event.detail == 1 => {
                from = on(at(&event)).map(|screen| (at(&event), screen));
            }
            Event::MotionNotify(event) => {
                if let Some((begin, (_, screen))) = from {
                    let before = now;
                    now = between(begin, (event.root_x.into(), event.root_y.into()), screen);
                    if now != before {
                        overlay.draw(before, now)?;
                    }
                }
            }
            Event::ButtonRelease(event) if event.detail == 1 => {
                let Some((begin, (monitor, screen))) = from.take() else { continue };
                if let Some([x, y, width, height]) = between(begin, at(&event), screen) {
                    return Ok(Some(Area { monitor, x, y, width, height }));
                }
                // (Only clicked: once more.)
                overlay.draw(now.take(), None)?;
            }
            _ => {}
        }
    }
}

/// Waits for the user. (The window and everything else of it goes with the connection.)
pub fn choose() -> Option<Area> {
    choose_here().unwrap_or_else(|err| {
        eprintln!("recorder: {err}");
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_stays_on_its_screen() {
        let screen = [1920, 0, 1280, 1024];
        assert_eq!(between((2000, 100), (2101, 201), screen), Some([2000, 100, 100, 100]));
        // Dragged to the left and over the edge.
        assert_eq!(between((2000, 100), (1500, 50), screen), Some([1920, 50, 80, 50]));
        assert_eq!(between((2000, 100), (2005, 300), screen), None);
    }
}
