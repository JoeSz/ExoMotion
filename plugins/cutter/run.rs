//! Runs ffmpeg: tells how far it is, and stops, pauses and goes on with it.
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

/// What the user wants meanwhile.
#[derive(Default)]
pub struct Signals {
    pub cancel: AtomicBool,
    /// Only this file.
    pub skip: AtomicBool,
    pub pause: AtomicBool,
    /// ExoMotion has ended: nothing new is begun any more.
    pub gone: AtomicBool,
}

impl Signals {
    pub fn over(&self) -> bool {
        [&self.cancel, &self.skip, &self.gone].iter().any(|signal| signal.load(Ordering::Relaxed))
    }
}

/// Why it did not come to its end.
#[derive(Debug, PartialEq)]
pub enum Broken {
    ByUser,
    Failed(String),
}

impl From<String> for Broken {
    fn from(reason: String) -> Broken {
        Broken::Failed(reason)
    }
}

/// How far ffmpeg is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub seconds: f64,
    pub bytes: u64,
    pub speed: f64,
}

/// A program without a window of its own.
pub fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The same behind everything else that runs: the computer can still be used.
fn patient(program: &Path) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW_BELOW_NORMAL: u32 = 0x0800_0000 | 0x4000;
        let mut command = command(program);
        command.creation_flags(NO_WINDOW_BELOW_NORMAL);
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = command(Path::new("nice"));
        command.args(["-n", "10"]).arg(program);
        command
    }
}

/// Stops the process where it is, or lets it go on.
#[cfg(not(windows))]
fn hold(child: &Child, still: bool) {
    // (`nice` becomes ffmpeg: it is the same process.)
    let _ =
        Command::new("kill").args([if still { "-STOP" } else { "-CONT" }, &child.id().to_string()]).status();
}

#[cfg(windows)]
fn hold(child: &Child, still: bool) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::HANDLE;
    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(process: HANDLE) -> i32;
        fn NtResumeProcess(process: HANDLE) -> i32;
    }
    // SAFETY: a process of ours, its handle lives as long as `child`.
    unsafe {
        let process = child.as_raw_handle() as HANDLE;
        if still {
            NtSuspendProcess(process);
        } else {
            NtResumeProcess(process);
        }
    }
}

/// One line of `-progress`. `true`: a block is complete.
fn take(line: &str, now: &mut Now) -> bool {
    let Some((name, value)) = line.split_once('=') else { return false };
    let value = value.trim();
    match name {
        "out_time_us" => now.seconds = value.parse::<f64>().map_or(now.seconds, |us| (us / 1e6).max(0.0)),
        "total_size" => now.bytes = value.parse().unwrap_or(now.bytes),
        "speed" => now.speed = value.trim_end_matches('x').parse().unwrap_or(now.speed),
        "progress" => return true,
        _ => {}
    }
    false
}

/// Waits until ffmpeg has done this. `report` hears how far it is, `held` when it pauses or goes on.
pub fn run(
    ffmpeg: &Path,
    words: &[String],
    signals: &Signals,
    report: &mut dyn FnMut(Now),
    held: &dyn Fn(bool),
) -> Result<(), Broken> {
    run_in(None, ffmpeg, words, signals, report, held)
}

/// The same with a folder in which it runs. (In the words for x265 a path cannot stand: ":" ends a word there.)
pub fn run_in(
    folder: Option<&Path>,
    ffmpeg: &Path,
    words: &[String],
    signals: &Signals,
    report: &mut dyn FnMut(Now),
    held: &dyn Fn(bool),
) -> Result<(), Broken> {
    let mut order = patient(ffmpeg);
    if let Some(folder) = folder {
        order.current_dir(folder);
    }
    let mut child = order
        .args(["-hide_banner", "-nostdin", "-nostats", "-loglevel", "error", "-progress", "pipe:1", "-y"])
        .args(words)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| Broken::Failed(format!("ffmpeg: {err}")))?;
    let (output, errors) = (child.stdout.take(), child.stderr.take());
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in output.into_iter().flat_map(|output| BufReader::new(output).lines().map_while(Result::ok))
        {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let reason = std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(mut errors) = errors {
            // (A broken file may give a message for every picture.)
            let _ = (&mut errors).take(20_000).read_to_end(&mut text);
            let _ = std::io::copy(&mut errors, &mut std::io::sink());
        }
        String::from_utf8_lossy(&text).trim().lines().next().unwrap_or("ffmpeg").to_string()
    });
    let (mut now, mut still) = (Now::default(), false);
    loop {
        if signals.over() {
            if still {
                hold(&child, false);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(Broken::ByUser);
        }
        let wanted = signals.pause.load(Ordering::Relaxed);
        if wanted != still {
            still = wanted;
            hold(&child, still);
            held(still);
        }
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => {
                if take(&line, &mut now) {
                    report(now);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let good = child.wait().is_ok_and(|status| status.success());
    let reason = reason.join().unwrap_or_default();
    if good {
        Ok(())
    } else {
        Err(Broken::Failed(reason))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_far_it_is() {
        let mut now = Now::default();
        let block = "frame=10\ntotal_size=4096\nout_time_us=2500000\nspeed=1.5x\nprogress=continue";
        assert_eq!(block.lines().filter(|line| take(line, &mut now)).count(), 1);
        assert_eq!(now, Now { seconds: 2.5, bytes: 4096, speed: 1.5 });
        take("out_time_us=N/A", &mut now);
        assert_eq!(now.seconds, 2.5);
    }
}
