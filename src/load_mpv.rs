//! Windows: loads libmpv from the release of the mpv project itself, when the user presses the button. (From ExoImageViewer,
//! src/models.rs and src/video.rs.) Elsewhere it comes with the packages of the system.
#![cfg_attr(not(windows), allow(dead_code))]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const USER_AGENT: &str = concat!("ExoMotion/", env!("CARGO_PKG_VERSION"), " (desktop video player)");
const STOPPED: &str = "stopped";

/// A packed file inside a .zip: only this part is loaded.
struct Part {
    at: u64,
    size: u64,
}

struct File {
    address: &'static str,
    size: u64,
    sha256: &'static str,
    part: Part,
}

/// (The one under the LGPL.)
const MPV: File = File {
    address: "https://github.com/mpv-player/mpv/releases/download/v0.42.0/libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip",
    size: 125_790_720,
    sha256: "94fb87247732c59915cd59808bc582e843a71c22214b7b6c1e5563aa8149cef4",
    part: Part { at: 826_468, size: 55_443_558 },
};

pub const NAME: &str = "libmpv-2.dll";

pub fn is_possible() -> bool {
    cfg!(all(windows, target_arch = "x86_64"))
}

/// Beside the settings, because it can always be written there.
pub fn folder() -> Option<PathBuf> {
    Some(crate::settings::recent()?.with_file_name("mpv"))
}

/// Waits: not on the thread of the window. `report`: how much of it is there, 0 to 1.
pub fn load(report: &dyn Fn(f32), stop: &AtomicBool) -> Result<(), String> {
    let folder = folder().ok_or("no folder")?;
    let place = folder.join(NAME);
    let said = |err: std::io::Error| format!("{}: {err}", place.display());
    std::fs::create_dir_all(&folder).map_err(said)?;
    // Under another name until it is complete and checked.
    let trial = folder.join(format!("{NAME}.part"));
    let share = |loaded: u64| report(loaded as f32 / MPV.part.size as f32);
    let result = fetch(&MPV, &trial, &share, stop).and_then(|()| std::fs::rename(&trial, &place).map_err(said));
    if result.is_err() {
        let _ = std::fs::remove_file(&trial);
    }
    result
}

/// Counts what goes through it, and ends when the user stops.
struct Counted<'a, R> {
    inner: R,
    loaded: u64,
    report: &'a dyn Fn(u64),
    stop: &'a AtomicBool,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(std::io::Error::other(STOPPED));
        }
        let read = self.inner.read(buffer)?;
        self.loaded += read as u64;
        (self.report)(self.loaded);
        Ok(read)
    }
}

fn fetch(file: &File, target: &Path, report: &dyn Fn(u64), stop: &AtomicBool) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        // (No data for so long: the connection is gone.)
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(6 * 3600)))
        .build()
        .into();
    let mut request = agent.get(file.address).header("User-Agent", USER_AGENT);
    let part = &file.part;
    request = request.header("Range", format!("bytes={}-{}", part.at, part.at + part.size - 1));
    let answer = request.call().map_err(|err| err.to_string())?;
    let whole = answer.status() != 206;
    let mut body = answer.into_body().into_with_config().limit(u64::MAX).reader();
    let said = |err: std::io::Error| {
        let text = err.to_string();
        if text.contains(STOPPED) {
            STOPPED.to_string()
        } else {
            text
        }
    };
    if whole {
        // A server that does not know parts: what comes before is thrown away.
        std::io::copy(&mut (&mut body).take(part.at), &mut std::io::sink()).map_err(said)?;
    }
    let input = Counted { inner: body.take(file.part.size), loaded: 0, report, stop };
    // One byte more than expected is noticed, not written for ever.
    let mut content = flate2::read::DeflateDecoder::new(input).take(file.size + 1);
    let mut output = std::fs::File::create(target).map_err(|err| format!("{}: {err}", target.display()))?;
    let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
    let (mut block, mut written) = (vec![0; 1 << 16], 0);
    loop {
        let read = content.read(&mut block).map_err(said)?;
        if read == 0 {
            break;
        }
        output.write_all(&block[..read]).map_err(said)?;
        sum.update(&block[..read]);
        written += read as u64;
    }
    output.sync_all().map_err(said)?;
    let sum: String = sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    if written != file.size || !sum.eq_ignore_ascii_case(file.sha256) {
        return Err("SHA-256".into());
    }
    Ok(())
}
