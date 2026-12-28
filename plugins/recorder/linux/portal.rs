//! Wayland: no program may look at the screen by itself. The desktop asks the user what may be recorded (xdg-desktop-portal, ScreenCast) and
//! gives the pictures through PipeWire; GStreamer takes them from there and hands them to ffmpeg through a named pipe.
use crate::plan::Source;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value};

const PLACE: &str = "org.freedesktop.portal.Desktop";
const OBJECT: &str = "/org/freedesktop/portal/desktop";
const CAST: &str = "org.freedesktop.portal.ScreenCast";

/// What the user has allowed. It lasts until the recording is over, also while it pauses.
struct Shared {
    desktop: Connection,
    session: OwnedObjectPath,
    node: u32,
    size: (i32, i32),
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

type Words = HashMap<&'static str, Value<'static>>;
type Told = HashMap<String, OwnedValue>;

/// GStreamer with its part for PipeWire is there. `Err`: what is missing.
pub fn is_there() -> Result<(), String> {
    if std::env::var_os("EXOMOTION_TEST_PORTAL").is_some() {
        return Ok(());
    }
    let found = Command::new("gst-inspect-1.0")
        .arg("pipewiresrc")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match found {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("GStreamer: gst-plugin-pipewire (gstreamer1.0-pipewire)".into()),
        Err(_) => Err("GStreamer (gst-launch-1.0)".into()),
    }
}

/// Asks the portal something and waits for its answer, which comes as a signal.
fn ask(
    desktop: &Connection,
    method: &str,
    session: Option<&ObjectPath>,
    mut words: Words,
) -> Result<Told, String> {
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let said = |err: zbus::Error| err.to_string();
    let token = format!("exomotion{}", NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let own =
        desktop.unique_name().map(|name| name.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let request = format!("/org/freedesktop/portal/desktop/request/{own}/{token}");
    words.insert("handle_token", token.into());
    // First listen, then ask: the answer may be quick.
    let waiting = Proxy::new(desktop, PLACE, request, "org.freedesktop.portal.Request").map_err(said)?;
    let mut answers = waiting.receive_signal("Response").map_err(said)?;
    let cast = Proxy::new(desktop, PLACE, OBJECT, CAST).map_err(said)?;
    let _: OwnedObjectPath = match (method, session) {
        ("Start", Some(session)) => cast.call(method, &(session, "", words)),
        (_, Some(session)) => cast.call(method, &(session, words)),
        (_, None) => cast.call(method, &(words,)),
    }
    .map_err(said)?;
    let answer = answers.next().ok_or("no answer")?;
    let (code, told): (u32, Told) = answer.body().deserialize().map_err(said)?;
    match code {
        0 => Ok(told),
        1 => Err("not allowed".into()),
        _ => Err(format!("ScreenCast: {method}")),
    }
}

/// The user chooses in the window of the desktop.
pub fn open(pointer: bool) -> Result<(), String> {
    is_there()?;
    close();
    let desktop = Connection::session().map_err(|err| err.to_string())?;
    let words: Words = HashMap::from([("session_handle_token", Value::from("exomotion"))]);
    let told = ask(&desktop, "CreateSession", None, words)?;
    let session: String = told
        .get("session_handle")
        .and_then(|value| String::try_from(value.clone()).ok())
        .ok_or("no session")?;
    let session = OwnedObjectPath::try_from(session).map_err(|err| err.to_string())?;
    // 1 and 2: screens and windows. The pointer: 1 hidden, 2 in the picture.
    let words: Words = HashMap::from([
        ("types", Value::from(3_u32)),
        ("multiple", Value::from(false)),
        ("cursor_mode", Value::from(if pointer { 2_u32 } else { 1 })),
    ]);
    ask(&desktop, "SelectSources", Some(&session), words)?;
    let told = ask(&desktop, "Start", Some(&session), HashMap::new())?;
    let streams = told.get("streams").cloned().ok_or("no picture")?;
    let streams: Vec<(u32, Told)> =
        streams.try_into().map_err(|err: zbus::zvariant::Error| err.to_string())?;
    let (node, about) = streams.into_iter().next().ok_or("no picture")?;
    let size: (i32, i32) =
        about.get("size").and_then(|size| size.clone().try_into().ok()).ok_or("the size is not told")?;
    *SHARED.lock().unwrap_or_else(|err| err.into_inner()) = Some(Shared { desktop, session, node, size });
    Ok(())
}

/// The sign that the screen is shared goes away.
pub fn close() {
    let shared = SHARED.lock().unwrap_or_else(|err| err.into_inner()).take();
    if let Some(shared) = shared {
        let session = Proxy::new(&shared.desktop, PLACE, shared.session, "org.freedesktop.portal.Session");
        let _ = session.and_then(|session| session.call_method("Close", &()).map(drop));
    }
}

/// GStreamer while it hands over pictures.
pub struct Feeder {
    child: Child,
    pipe: PathBuf,
}

/// The words for GStreamer. The size may change meanwhile (a window): it is fitted into the first one.
fn words(input: &[&str], (width, height): (i32, i32), fps: i32, pipe: &Path) -> Vec<String> {
    let form = format!(
        "video/x-raw,format=NV12,width={width},height={height},framerate={fps}/1,pixel-aspect-ratio=1/1"
    );
    let mut all: Vec<String> = vec!["-q".into()];
    all.extend(input.iter().map(|word| (*word).to_string()));
    all.extend(
        ["!", "videoconvert", "!", "videoscale", "add-borders=true", "!", "videorate", "!"].map(String::from),
    );
    all.extend([form, "!".into(), "filesink".into(), format!("location={}", pipe.display())]);
    all.extend(["buffer-mode=unbuffered", "sync=false"].map(String::from));
    all
}

impl Feeder {
    /// Afterwards ffmpeg can open the source.
    pub fn start(fps: i32) -> Result<(Feeder, Source), String> {
        let shared = SHARED.lock().unwrap_or_else(|err| err.into_inner());
        // (For trials: moving pictures of GStreamer in place of a shared screen.)
        let test = std::env::var_os("EXOMOTION_TEST_PORTAL").is_some();
        let (node, size) = match &*shared {
            Some(shared) => (shared.node, shared.size),
            None if test => (0, (642, 362)),
            None => return Err("nothing is shared".into()),
        };
        // Lines of NV12 are a multiple of four long there.
        let size = (size.0 & !3, size.1 & !1);
        let folder = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let pipe = folder.join(format!("exomotion-screen-{}", std::process::id()));
        let _ = std::fs::remove_file(&pipe);
        let made =
            Command::new("mkfifo").args(["-m", "600"]).arg(&pipe).status().map_err(|err| err.to_string())?;
        if !made.success() {
            return Err(format!("mkfifo {}", pipe.display()));
        }
        let mut gstreamer = Command::new("gst-launch-1.0");
        let path = format!("path={node}");
        if let Some(shared) = &*shared {
            let cast = Proxy::new(&shared.desktop, PLACE, OBJECT, CAST).map_err(|err| err.to_string())?;
            let nothing: Words = HashMap::new();
            let remote: OwnedFd = cast
                .call("OpenPipeWireRemote", &(&shared.session, nothing))
                .map_err(|err| err.to_string())?;
            // The connection to PipeWire is its input, number 0.
            gstreamer.stdin(Stdio::from(std::os::fd::OwnedFd::from(remote)));
            let input = ["pipewiresrc", "fd=0", &path, "do-timestamp=true", "keepalive-time=1000"];
            gstreamer.args(words(&input, size, fps, &pipe));
        } else {
            gstreamer.stdin(Stdio::null());
            gstreamer.args(words(&["videotestsrc", "is-live=true"], size, fps, &pipe));
        }
        let child =
            gstreamer.stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|err| err.to_string())?;
        let source = Source::Pipe { path: pipe.clone(), width: size.0, height: size.1 };
        Ok((Feeder { child, pipe }, source))
    }
}

impl Drop for Feeder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.pipe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_gstreamer_is_told() {
        let all = words(&["videotestsrc"], (640, 360), 30, Path::new("/run/x"));
        assert_eq!(all[..3], ["-q", "videotestsrc", "!"]);
        assert!(all.iter().any(|word| word.contains("width=640,height=360,framerate=30/1")), "{all:?}");
        assert!(all.contains(&"location=/run/x".to_string()));
    }
}
