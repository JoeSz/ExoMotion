//! The small picture over the slider: which scene is there? A second, small mpv shows it: without sound, by the processor, with the nearest
//! key picture. It begins with the first wish and ends when nobody has wished anything for a while.
use crate::mpv::{Event, Mpv, SmallDrawing};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const WIDTH: f64 = 240.0;
const HIGHEST: f64 = 180.0;
/// So long it waits for the next wish before it gives its memory back.
const REST: Duration = Duration::from_secs(20);
/// So long a picture may take (a slow disk).
const PATIENCE: Duration = Duration::from_secs(4);

pub struct Wish {
    pub file: String,
    /// In seconds.
    pub at: f64,
    /// Width through height.
    pub shape: f64,
}

pub type Picture = SharedPixelBuffer<Rgba8Pixel>;

pub struct Previews {
    send: Sender<Wish>,
}

impl Previews {
    /// `show` is called in another thread with every picture that is ready.
    pub fn start(show: impl Fn(Picture) + Send + 'static) -> Previews {
        let (send, wishes) = channel();
        let work = move || {
            while let Ok(wish) = wishes.recv() {
                if let Err(err) = pictures(wish, &wishes, &show) {
                    eprintln!("exomotion: preview: {err}");
                }
            }
        };
        if let Err(err) = std::thread::Builder::new().name("previews".into()).spawn(work) {
            eprintln!("exomotion: preview: {err}");
        }
        Previews { send }
    }

    pub fn wish(&self, wish: Wish) {
        let _ = self.send.send(wish);
    }
}

fn newest(mut wish: Wish, wishes: &Receiver<Wish>) -> Wish {
    while let Ok(newer) = wishes.try_recv() {
        wish = newer;
    }
    wish
}

/// The size of the small picture: as wide as the box, or as high.
fn size(shape: f64) -> (u32, u32) {
    let shape = if shape.is_finite() && shape > 0.05 { shape } else { 16.0 / 9.0 };
    let width = WIDTH.min(HIGHEST * shape);
    (width.round().max(16.0) as u32, (width / shape).round().max(16.0) as u32)
}

/// Shows one after the other until nobody asks any more.
fn pictures(first: Wish, wishes: &Receiver<Wish>, show: &impl Fn(Picture)) -> Result<(), String> {
    let mpv = Mpv::start(&[
        ("config", "no"),
        ("terminal", "no"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("vo", "libmpv"),
        ("aid", "no"),
        ("sid", "no"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("cover-art-auto", "no"),
        ("idle", "yes"),
        ("pause", "yes"),
        ("keep-open", "yes"),
        // The nearest key picture: a large file is quick, too.
        ("hr-seek", "no"),
        ("hwdec", "no"),
        ("vd-lavc-threads", "2"),
        ("vd-lavc-fast", "yes"),
        ("vd-lavc-skiploopfilter", "all"),
        ("demuxer-readahead-secs", "0"),
        ("demuxer-max-bytes", "8MiB"),
        ("sws-fast", "yes"),
    ])?;
    let drawing = SmallDrawing::new(&mpv)?;
    let (mut wish, mut open) = (first, String::new());
    loop {
        wish = newest(wish, wishes);
        let at = format!("{:.3}", wish.at.max(0.0));
        if wish.file == open {
            mpv.command(&["seek", &at, "absolute+keyframes"]);
        } else {
            open.clone_from(&wish.file);
            mpv.command(&["loadfile", &wish.file, "replace", "-1", &format!("start={at}")]);
        }
        let (width, height) = size(wish.shape);
        let mut picture = Picture::new(width, height);
        let (began, mut shown, mut drawn) = (Instant::now(), false, false);
        while !(shown && drawn) && began.elapsed() < PATIENCE {
            match mpv.wait_for(0.02) {
                Event::Shown => shown = true,
                Event::Failed(reason) => return Err(reason),
                Event::Over => return Ok(()),
                _ => {}
            }
            drawn |= drawing.draw(&mpv, picture.make_mut_bytes(), width, height);
        }
        if shown && drawn {
            show(picture);
        }
        wish = match wishes.recv_timeout(REST) {
            Ok(wish) => wish,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        };
    }
    drawing.end(&mpv);
    mpv.end();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_pictures_keep_their_shape() {
        assert_eq!(size(16.0 / 9.0), (240, 135));
        assert_eq!(size(2.4), (240, 100));
        // From a phone.
        assert_eq!(size(9.0 / 16.0), (101, 180));
        assert_eq!(size(f64::NAN), (240, 135));
        assert_eq!(size(0.0), (240, 135));
    }
}
