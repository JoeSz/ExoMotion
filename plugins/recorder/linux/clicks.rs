//! Shows where the mouse is clicked (X11): a yellow ring around it for a moment. It is a window with a hole that lets every click through, so
//! it is in the recording of a screen.
use crate::sources::connect;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{
    Arc as Round, ChangeGCAux, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateGCAux,
    CreateWindowAux, StackMode, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

const SIZE: u16 = 56;
const THICK: u16 = 6;
const SEEN: Duration = Duration::from_millis(350);
const YELLOW: u32 = 0x00FF_D030;

pub struct Clicks {
    ends: Arc<AtomicBool>,
}

type Tried<T> = Result<T, Box<dyn std::error::Error>>;

fn ring(x11: &RustConnection, root: Window) -> Tried<Window> {
    let (window, mask, gc) = (x11.generate_id()?, x11.generate_id()?, x11.generate_id()?);
    let how = CreateWindowAux::new().override_redirect(1).background_pixel(YELLOW);
    x11.create_window(0, window, root, 0, 0, SIZE, SIZE, 0, WindowClass::INPUT_OUTPUT, 0, &how)?;
    x11.create_pixmap(1, mask, root, SIZE, SIZE)?;
    x11.create_gc(gc, mask, &CreateGCAux::new().foreground(0))?;
    let all = x11rb::protocol::xproto::Rectangle { x: 0, y: 0, width: SIZE, height: SIZE };
    x11.poly_fill_rectangle(mask, gc, &[all])?;
    let round = |edge: u16| {
        let size = SIZE - 2 * edge - 1;
        Round { x: edge as i16, y: edge as i16, width: size, height: size, angle1: 0, angle2: 360 * 64 }
    };
    x11.change_gc(gc, &ChangeGCAux::new().foreground(1))?;
    x11.poly_fill_arc(mask, gc, &[round(0)])?;
    x11.change_gc(gc, &ChangeGCAux::new().foreground(0))?;
    x11.poly_fill_arc(mask, gc, &[round(THICK)])?;
    x11.shape_mask(SO::SET, SK::BOUNDING, window, 0, 0, mask)?;
    // Nothing of it takes a click.
    x11.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &[])?;
    Ok(window)
}

fn follow(ends: &AtomicBool) -> Tried<()> {
    let (x11, root) = connect().ok_or("no X11")?;
    let window = ring(&x11, root)?;
    x11.xinput_xi_query_version(2, 2)?.reply()?;
    let masks =
        [EventMask { deviceid: Device::ALL_MASTER.into(), mask: vec![XIEventMask::RAW_BUTTON_PRESS] }];
    x11.xinput_xi_select_events(root, &masks)?;
    x11.flush()?;
    let mut since: Option<Instant> = None;
    while !ends.load(Ordering::Relaxed) {
        while let Some(event) = x11.poll_for_event()? {
            // (4 and more: the wheel.)
            if matches!(event, Event::XinputRawButtonPress(press) if press.detail <= 3) {
                let mouse = x11.query_pointer(root)?.reply()?;
                let half = i32::from(SIZE / 2);
                let place = ConfigureWindowAux::new()
                    .x(i32::from(mouse.root_x) - half)
                    .y(i32::from(mouse.root_y) - half)
                    .stack_mode(StackMode::ABOVE);
                x11.configure_window(window, &place)?;
                x11.map_window(window)?;
                x11.flush()?;
                since = Some(Instant::now());
            }
        }
        if since.is_some_and(|since| since.elapsed() > SEEN) {
            since = None;
            x11.unmap_window(window)?;
            x11.flush()?;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(())
}

impl Clicks {
    pub fn show() -> Option<Clicks> {
        if crate::sources::is_wayland() {
            return None;
        }
        let ends = Arc::new(AtomicBool::new(false));
        let told = ends.clone();
        std::thread::spawn(move || {
            if let Err(err) = follow(&told) {
                eprintln!("recorder: clicks: {err}");
            }
        });
        Some(Clicks { ends })
    }
}

impl Drop for Clicks {
    fn drop(&mut self) {
        self.ends.store(true, Ordering::Relaxed);
    }
}
