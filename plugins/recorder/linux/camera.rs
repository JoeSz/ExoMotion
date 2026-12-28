//! The camera (Linux): which ones there are (Video4Linux), and its picture in a small window of its own that always lies in front (X11). It is
//! dragged with the mouse, the wheel makes it larger, and what is seen on the screen is in the recording.
use crate::plan::{camera_input, Source, TEST_CAMERA};
use crate::recording::{command, fitting};
use crate::sources::{connect, is_wayland};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use x11rb::connection::{Connection, RequestConnection as _};
use x11rb::protocol::xproto::{
    ConfigureWindowAux, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, ImageFormat, StackMode,
    WindowClass,
};
use x11rb::protocol::Event;

/// The picture that ffmpeg gives; the window shows it in its own size.
const WIDTH: usize = 640;
const HEIGHT: usize = 360;
/// From the edge of what is recorded.
const EDGE: i32 = 24;

/// How ffmpeg finds each camera, and its name.
pub fn all(_ffmpeg: &Path) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten() {
        let read = |name: &str| {
            std::fs::read_to_string(entry.path().join(name)).unwrap_or_default().trim().to_string()
        };
        // (A camera has more than one device: the first one gives the pictures.)
        if read("index") == "0" {
            all.push((format!("/dev/{}", entry.file_name().to_string_lossy()), read("name")));
        }
    }
    all.sort();
    if std::env::var_os("EXOMOTION_TEST_CAMERA").is_some() {
        all.push((TEST_CAMERA.into(), "Test".into()));
    }
    all
}

/// What `-list_formats` tells: the largest packed picture up to this size. Empty: as the camera likes it.
fn best_mode(told: &str, most: (u32, u32)) -> Vec<String> {
    let mut best: Option<(u32, String)> = None;
    for line in told.lines().filter(|line| line.contains("Compressed:") && line.contains("mjpeg")) {
        for size in line.split_whitespace() {
            let Some((width, height)) = size.split_once('x') else { continue };
            let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else { continue };
            let larger = best.as_ref().is_none_or(|(before, _)| width * height > *before);
            if width <= most.0 && height <= most.1 && larger {
                best = Some((width * height, size.into()));
            }
        }
    }
    best.map(|(_, size)| ["-input_format", "mjpeg", "-video_size", &size].map(String::from).into())
        .unwrap_or_default()
}

pub fn source(ffmpeg: &Path, id: &str, most: (u32, u32)) -> Source {
    let told = command(ffmpeg)
        .args(["-hide_banner", "-f", "v4l2", "-list_formats", "all", "-i", id])
        .output()
        .map(|told| String::from_utf8_lossy(&told.stderr).into_owned());
    Source::Camera { id: id.into(), mode: best_mode(&told.unwrap_or_default(), most) }
}

#[derive(Default)]
struct Shared {
    picture: Mutex<Vec<u8>>,
    new: AtomicBool,
    ends: AtomicBool,
    /// x, y, width, height that the window shall have.
    place: Mutex<Option<[i32; 4]>>,
    over: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub struct Camera {
    pub id: String,
    child: Child,
    shared: Arc<Shared>,
}

/// The picture in another size: every point takes the one that lies there.
fn scaled(picture: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let line = y * HEIGHT / height * WIDTH * 4;
        for x in 0..width {
            let at = line + x * WIDTH / width * 4;
            out.extend_from_slice(&picture[at..at + 4]);
        }
    }
    out
}

fn window(shared: &Shared) -> Result<(), Box<dyn std::error::Error>> {
    let (x11, root) = connect().ok_or("no X11")?;
    let depth = x11.setup().roots.iter().find(|one| one.root == root).map_or(24, |one| one.root_depth);
    let (window, gc) = (x11.generate_id()?, x11.generate_id()?);
    let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_MOTION | EventMask::EXPOSURE;
    let how = CreateWindowAux::new().override_redirect(1).background_pixel(0).event_mask(events);
    x11.create_window(depth, window, root, 0, 0, 320, 180, 0, WindowClass::INPUT_OUTPUT, 0, &how)?;
    x11.create_gc(gc, window, &CreateGCAux::new().graphics_exposures(0))?;
    let ([mut x, mut y, mut width, mut height], mut from) = ([0, 0, 320, 180], (0, 0));
    let mut seen = false;
    while !shared.ends.load(Ordering::Relaxed) {
        let mut moved = lock(&shared.place).take().inspect(|place| [x, y, width, height] = *place).is_some();
        let mut draws = shared.new.swap(false, Ordering::Relaxed);
        while let Some(event) = x11.poll_for_event()? {
            match event {
                Event::ButtonPress(event) if event.detail == 1 => {
                    from = (i32::from(event.root_x) - x, i32::from(event.root_y) - y);
                }
                // The wheel: larger and smaller around its middle.
                Event::ButtonPress(event) if event.detail == 4 || event.detail == 5 => {
                    let wide = (width + if event.detail == 4 { 32 } else { -32 }).clamp(160, 960);
                    let high = wide * HEIGHT as i32 / WIDTH as i32;
                    (x, y) = (x + (width - wide) / 2, y + (height - high) / 2);
                    (width, height, moved) = (wide, high, true);
                }
                Event::MotionNotify(event) => {
                    (x, y) = (i32::from(event.root_x) - from.0, i32::from(event.root_y) - from.1);
                    moved = true;
                }
                Event::Expose(_) => draws = true,
                _ => {}
            }
        }
        if moved {
            let place = ConfigureWindowAux::new().x(x).y(y).width(width as u32).height(height as u32);
            x11.configure_window(window, &place.stack_mode(StackMode::ABOVE))?;
            if !std::mem::replace(&mut seen, true) {
                x11.map_window(window)?;
            }
            draws = true;
        }
        if draws && seen {
            let picture = lock(&shared.picture).clone();
            if picture.len() == WIDTH * HEIGHT * 4 {
                let (wide, high) = (width as usize, height as usize);
                let data = scaled(&picture, wide, high);
                let lines = ((x11.maximum_request_bytes() - 64) / (wide * 4)).max(1);
                for (number, part) in data.chunks(wide * 4 * lines).enumerate() {
                    let (top, count) = ((number * lines) as i16, (part.len() / (wide * 4)) as u16);
                    x11.put_image(
                        ImageFormat::Z_PIXMAP,
                        window,
                        gc,
                        wide as u16,
                        count,
                        0,
                        top,
                        0,
                        depth,
                        part,
                    )?;
                }
            }
        }
        x11.flush()?;
        std::thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

impl Camera {
    /// `inside`: x, y, width and height of what is recorded; it begins in the lower right corner of that.
    pub fn show(ffmpeg: &Path, id: &str, inside: [i32; 4]) -> Result<Camera, String> {
        if is_wayland() {
            return Err("Wayland".into());
        }
        let fit = format!(
            "fps=30,scale={WIDTH}:{HEIGHT}:force_original_aspect_ratio=increase,crop={WIDTH}:{HEIGHT},format=bgra"
        );
        let mut child = command(ffmpeg)
            .args(["-hide_banner", "-nostats", "-loglevel", "error"])
            .args(fitting(ffmpeg, camera_input(&source(ffmpeg, id, (1280, 720)))))
            .args(["-vf", &fit, "-f", "rawvideo", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| err.to_string())?;
        let (output, errors) = (child.stdout.take(), child.stderr.take());
        let shared = Arc::new(Shared::default());
        let (reading, showing) = (shared.clone(), shared.clone());
        std::thread::spawn(move || {
            let reason = std::thread::spawn(move || {
                let mut text = Vec::new();
                errors.map(|mut errors| errors.read_to_end(&mut text));
                String::from_utf8_lossy(&text).trim().lines().last().unwrap_or("ffmpeg").to_string()
            });
            let mut picture = vec![0; WIDTH * HEIGHT * 4];
            if let Some(mut output) = output {
                while output.read_exact(&mut picture).is_ok() {
                    lock(&reading.picture).clone_from(&picture);
                    reading.new.store(true, Ordering::Relaxed);
                }
            }
            *lock(&reading.over) = Some(reason.join().unwrap_or_default());
        });
        std::thread::spawn(move || {
            if let Err(err) = window(&showing) {
                *lock(&showing.over) = Some(err.to_string());
            }
        });
        let camera = Camera { id: id.into(), child, shared };
        camera.place(inside);
        Ok(camera)
    }

    /// A quarter of the width, in the corner.
    pub fn place(&self, [x, y, width, height]: [i32; 4]) {
        let wide = (width / 4).clamp(160, 640);
        let high = wide * HEIGHT as i32 / WIDTH as i32;
        let (left, top) = (x + width - wide - EDGE, y + height - high - EDGE);
        *lock(&self.shared.place) = Some([left.max(x), top.max(y), wide, high]);
    }

    /// The reason, when the camera has ended by itself.
    pub fn over(&self) -> Option<String> {
        lock(&self.shared.over).clone()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.shared.ends.store(true, Ordering::Relaxed);
        // (Waits: afterwards the camera is free for others.)
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_picture_that_fits() {
        let told = "[video4linux2,v4l2 @ 0x1] Raw       :     yuyv422 :           YUYV 4:2:2 : 640x480 1920x1080\n\
                    [video4linux2,v4l2 @ 0x1] Compressed:       mjpeg :          Motion-JPEG : 640x480 1280x720 1920x1080\n";
        assert_eq!(best_mode(told, (1280, 720)), ["-input_format", "mjpeg", "-video_size", "1280x720"]);
        assert!(best_mode("nothing", (1280, 720)).is_empty());
    }
}
