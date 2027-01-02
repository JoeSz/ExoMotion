//! Plugins, as in ExoImageViewer: a folder with a `plugin.toml` in one of the folders `plugins`. Two kinds: a program of its own,
//! which is talked with in lines (src/talk.rs), and a library that is loaded into this program. For those who write one:
//! docs/plugins.md. The part of the window is app/plugins.rs.
use crate::talk::{pack, unpack};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::io::{BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Of the library functions, and `api` in the plugin.toml of a library.
const LIBRARY_API: u32 = 1;
/// Of the messages, and `api` in the plugin.toml of a program. (1: lines with tabs, never in a published version.)
const PROGRAM_API: u32 = 2;
/// After "cancel" a program has this time to stop by itself.
const LAST_WORDS: Duration = Duration::from_secs(2);
/// The one that records the screen.
pub const RECORDER: &str = "recorder";
/// The one that cuts and converts.
pub const CUTTER: &str = "cutter";
/// The one that plays on other devices.
pub const CAST: &str = "cast";
/// The remote control.
pub const REMOTE: &str = "remote";
/// Those of this project: on until the user switches them off. All others are off until they are switched on.
const OWN: [&str; 4] = [RECORDER, CUTTER, CAST, REMOTE];
/// It was one of them until 0.23.0. An update leaves its folder beside the program.
const GONE: &str = "subtitles";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Program,
    Library,
}

/// What an action works with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    /// The file that is open, and where it is.
    #[default]
    File,
    None,
}

/// Texts by language ("de", "hu").
pub type Names = BTreeMap<String, String>;

/// The one for this language, else the usual one.
pub fn in_language<'a>(names: &'a Names, usual: &'a str, language: &str) -> &'a str {
    names.get(language).map_or(usual, String::as_str)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Action {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub labels: Names,
    #[serde(default)]
    pub input: Input,
}

/// `plugin.toml`
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Plugin {
    pub api: u32,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub name: String,
    #[serde(default)]
    pub names: Names,
    /// One sentence about what it does.
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub abouts: Names,
    #[serde(default)]
    pub version: String,
    /// Without the ending of the system.
    pub file: String,
    /// "windows", "linux", "macos"; empty: all of them.
    #[serde(default)]
    pub systems: Vec<String>,
    #[serde(default, rename = "action")]
    pub actions: Vec<Action>,
    /// `[recorder]`: it records the screen; the talk with it: app/recorder.rs.
    pub recorder: Option<toml::Table>,
    /// `[cutter]`: it cuts and converts; the talk with it: app/cutter.rs.
    pub cutter: Option<toml::Table>,
    /// `[cast]`: it plays on other devices (app/cast.rs).
    pub cast: Option<toml::Table>,
    /// `[remote]`: the remote control (app/remote.rs).
    pub remote: Option<toml::Table>,
    /// The name of the folder; the settings hold it for those that are switched.
    #[serde(skip)]
    pub id: String,
    #[serde(skip)]
    pub folder: PathBuf,
}

/// What the user has switched, by the names of the folders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Switched {
    pub on: Vec<String>,
    /// Only of those that come with the program.
    pub off: Vec<String>,
}

/// A folder that is there, and what is wrong with it if it cannot be used.
pub struct Found {
    pub id: String,
    /// It came with the program.
    pub own: bool,
    pub plugin: Result<Plugin, String>,
}

impl Found {
    pub fn is_on(&self, switched: &Switched) -> bool {
        let has = |list: &[String]| list.contains(&self.id);
        if self.own {
            !has(&switched.off)
        } else {
            has(&switched.on)
        }
    }
}

/// The one where the user puts plugins: beside the settings.
pub fn own_folder() -> Option<PathBuf> {
    crate::settings::own("plugins")
}

/// Beside the program (for an AppImage: beside the file and inside it).
fn program_folders() -> Vec<PathBuf> {
    beside_program("plugins")
}

/// The folders of this name there.
pub fn beside_program(name: &str) -> Vec<PathBuf> {
    let files = [crate::integrate::program_file(), crate::integrate::running_file()];
    let mut folders: Vec<PathBuf> = files.iter().filter_map(|file| Some(file.parent()?.join(name))).collect();
    folders.dedup();
    folders
}

/// Everything that is there, by the names of the folders.
pub fn all() -> Vec<Found> {
    let program = program_folders();
    let folders: Vec<PathBuf> = own_folder().into_iter().chain(program.clone()).collect();
    all_in(&folders, &program)
}

/// The first one of a name counts: the user's own one before that of the program.
fn all_in(folders: &[PathBuf], program: &[PathBuf]) -> Vec<Found> {
    let mut found = BTreeMap::new();
    for entry in folders.iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten() {
        let (folder, id) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if folder.join("plugin.toml").is_file() && !found.contains_key(&id) {
            // (A foreign one with the name of ours is a foreign one.)
            let beside = program.iter().any(|own| folder.parent() == Some(own));
            if beside && id == GONE {
                continue;
            }
            let own = beside && OWN.contains(&id.as_str());
            found.insert(id.clone(), Found { id, own, plugin: read(&folder) });
        }
    }
    found.into_values().collect()
}

pub fn read(folder: &Path) -> Result<Plugin, String> {
    let text = std::fs::read_to_string(folder.join("plugin.toml")).map_err(|err| err.to_string())?;
    let mut plugin: Plugin = toml::from_str(&text).map_err(|err| err.message().to_string())?;
    plugin.id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    plugin.folder = folder.to_path_buf();
    let api = match plugin.kind {
        Kind::Program => PROGRAM_API,
        Kind::Library => LIBRARY_API,
    };
    if plugin.api != api {
        return Err(format!("api = {} (this program: {api})", plugin.api));
    }
    if !plugin.systems.is_empty() && !plugin.systems.iter().any(|system| system == std::env::consts::OS) {
        return Err(format!("systems = {:?}", plugin.systems));
    }
    let special =
        [&plugin.recorder, &plugin.cutter, &plugin.cast, &plugin.remote].iter().any(|part| part.is_some());
    if plugin.actions.is_empty() && !special {
        return Err("no [[action]]".into());
    }
    if special && plugin.kind != Kind::Program {
        return Err("[recorder], [cutter], [cast], [remote]: type = \"program\"".into());
    }
    plugin.path().map(|_| plugin)
}

impl Plugin {
    /// The program or library; it has to be inside the folder.
    pub fn path(&self) -> Result<PathBuf, String> {
        let file = Path::new(&self.file);
        if self.file.is_empty() || !file.components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(format!("file = \"{}\"", self.file));
        }
        let ending = match self.kind {
            Kind::Program => std::env::consts::EXE_SUFFIX,
            Kind::Library => std::env::consts::DLL_SUFFIX,
        };
        let plain = self.folder.join(file);
        let mut full = plain.clone().into_os_string();
        full.push(ending);
        let full = PathBuf::from(full);
        // (With the name as it stands: a script on Linux, for example.)
        let there = [&full, &plain].into_iter().find(|path| path.is_file()).cloned();
        there.ok_or_else(|| format!("{}: not found", full.display()))
    }
}

/// What a program with actions is told.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum Order<'a> {
    Run { action: &'a str, path: &'a str, position: f64 },
    Cancel,
}

/// What it answers.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum Answer {
    /// From 0 to 1.
    Progress {
        value: f32,
    },
    Text {
        text: String,
    },
    File {
        path: String,
    },
    Done,
    Failed {
        #[serde(default)]
        reason: String,
    },
    Cancelled,
}

/// A program that runs and is talked with; `A`: what it answers. When this goes, its input ends: then it finishes what it does and
/// ends, too.
pub struct Worker<A> {
    child: Child,
    input: Option<ChildStdin>,
    answers: Receiver<A>,
}

impl<A: DeserializeOwned + Send + 'static> Worker<A> {
    pub fn start(program: &Path) -> Result<Worker<A>, String> {
        let started = crate::web::command(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = started.map_err(|err| format!("{}: {err}", program.display()))?;
        let (send, answers) = channel();
        let (input, output) = (child.stdin.take(), child.stdout.take());
        std::thread::spawn(move || {
            for line in
                output.into_iter().flat_map(|output| BufReader::new(output).lines().map_while(Result::ok))
            {
                match unpack(&line) {
                    // (When nobody listens any more it is read all the same: a full pipe would stop the program.)
                    Some(answer) => drop(send.send(answer)),
                    // Not a message, or one of a later version.
                    None => eprintln!("exomotion: a plugin says: {line}"),
                }
            }
        });
        Ok(Worker { child, input, answers })
    }

    /// `false`: it does not listen any more.
    pub fn say(&mut self, order: &impl Serialize) -> bool {
        let Some(input) = &mut self.input else { return false };
        writeln!(input, "{}", pack(order)).and_then(|()| input.flush()).is_ok()
    }

    /// What it has said meanwhile; `Err`: it has ended.
    pub fn hear(&self) -> Result<Option<A>, ()> {
        match self.answers.try_recv() {
            Ok(answer) => Ok(Some(answer)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

impl<A> Drop for Worker<A> {
    fn drop(&mut self) {
        self.input = None;
        // (Linux: a program that has ended already is not left as a dead one in the list.)
        let _ = self.child.try_wait();
    }
}

/// What an action gets.
#[derive(Clone, Debug, Default)]
pub struct Media {
    /// Empty: nothing is open.
    pub file: String,
    pub position: f64,
}

/// What an action gives.
#[derive(Debug, Default, PartialEq)]
pub struct Given {
    pub text: Option<String>,
    /// To be opened.
    pub file: Option<String>,
}

/// Runs an action and waits for its end: not on the thread of the window. `Err("")`: it was stopped.
pub fn run(
    plugin: &Plugin,
    action: &str,
    media: &Media,
    report: &mut dyn FnMut(f32),
    stop: &Arc<AtomicBool>,
) -> Result<Given, String> {
    let path = plugin.path()?;
    match plugin.kind {
        Kind::Program => run_program(&path, action, media, report, stop),
        Kind::Library => run_library(&path, action, media, report, stop),
    }
}

fn run_program(
    path: &Path,
    action: &str,
    media: &Media,
    report: &mut dyn FnMut(f32),
    stop: &AtomicBool,
) -> Result<Given, String> {
    let mut worker = Worker::start(path)?;
    worker.say(&Order::Run { action, path: &media.file, position: media.position });
    let (mut given, mut stopping) = (Given::default(), None);
    loop {
        if stopping.is_none() && stop.load(Ordering::Relaxed) {
            worker.say(&Order::Cancel);
            stopping = Some(Instant::now());
        }
        if stopping.is_some_and(|since| since.elapsed() > LAST_WORDS) {
            let _ = worker.child.kill();
            let _ = worker.child.wait();
            return Err(String::new());
        }
        let answer = match worker.answers.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) if stopping.is_some() => return Err(String::new()),
            Err(RecvTimeoutError::Disconnected) => return Err("it ended without an answer".into()),
        };
        match answer {
            Answer::Progress { value } => report(value),
            Answer::Text { text } => given.text = Some(text),
            Answer::File { path } => given.file = Some(path),
            Answer::Done => return Ok(given),
            Answer::Failed { reason } if reason.is_empty() => return Err("failed".into()),
            Answer::Failed { reason } => return Err(reason),
            Answer::Cancelled => return Err(String::new()),
        }
    }
}

/// `ExoMedia` in docs/exomotion_plugin.h.
#[repr(C)]
struct RawMedia {
    size: u32,
    position: f64,
    file: *const c_char,
}

/// `ExoHost`
#[repr(C)]
struct RawHost {
    size: u32,
    context: *mut c_void,
    set_text: unsafe extern "C" fn(*mut c_void, *const c_char),
    open_file: unsafe extern "C" fn(*mut c_void, *const c_char),
    progress: unsafe extern "C" fn(*mut c_void, f32) -> i32,
    fail: unsafe extern "C" fn(*mut c_void, *const c_char),
}

struct Context<'a> {
    given: Given,
    failed: String,
    report: &'a mut dyn FnMut(f32),
    stop: &'a AtomicBool,
}

/// # Safety
/// `text` is null or a text that ends with 0.
unsafe fn text_of(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: promised by the caller.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

unsafe extern "C" fn set_text(context: *mut c_void, text: *const c_char) {
    // SAFETY: `context` is the one of `run_library`, which lives while the plugin runs.
    unsafe { (*context.cast::<Context>()).given.text = Some(text_of(text)) };
}

unsafe extern "C" fn open_file(context: *mut c_void, file: *const c_char) {
    // SAFETY: as above.
    unsafe { (*context.cast::<Context>()).given.file = Some(text_of(file)) };
}

unsafe extern "C" fn progress(context: *mut c_void, part: f32) -> i32 {
    // SAFETY: as above.
    let context = unsafe { &mut *context.cast::<Context>() };
    (context.report)(part);
    i32::from(context.stop.load(Ordering::Relaxed))
}

unsafe extern "C" fn fail(context: *mut c_void, reason: *const c_char) {
    // SAFETY: as above.
    unsafe { (*context.cast::<Context>()).failed = text_of(reason) };
}

fn run_library(
    path: &Path,
    action: &str,
    media: &Media,
    report: &mut dyn FnMut(f32),
    stop: &AtomicBool,
) -> Result<Given, String> {
    type Api = unsafe extern "C" fn() -> u32;
    type Run = unsafe extern "C" fn(*const c_char, *const RawMedia, *const RawHost) -> i32;
    let said = |err: libloading::Error| err.to_string();
    let words = |text: &str| CString::new(text).unwrap_or_default();
    let (action, file) = (words(action), words(&media.file));
    // SAFETY: the user has switched this plugin on; its functions have the types of docs/exomotion_plugin.h, and everything
    // that they get lives until they return.
    unsafe {
        let library = libloading::Library::new(path).map_err(said)?;
        let api = library.get::<Api>(b"exomotion_plugin_api\0").map_err(said)?();
        if api != LIBRARY_API {
            return Err(format!("api = {api} (this program: {LIBRARY_API})"));
        }
        let run = library.get::<Run>(b"exomotion_plugin_run\0").map_err(said)?;
        let mut context = Context { given: Given::default(), failed: String::new(), report, stop };
        let media =
            RawMedia { size: size_of::<RawMedia>() as u32, position: media.position, file: file.as_ptr() };
        let host = RawHost {
            size: size_of::<RawHost>() as u32,
            context: (&raw mut context).cast(),
            set_text,
            open_file,
            progress,
            fail,
        };
        let code = run(action.as_ptr(), &media, &host);
        if code == 0 {
            Ok(context.given)
        } else if stop.load(Ordering::Relaxed) {
            Err(String::new())
        } else {
            Err(if context.failed.is_empty() { format!("code {code}") } else { context.failed })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("exomotion-plugins-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn put(folder: &Path, id: &str, text: &str) {
        std::fs::create_dir_all(folder.join(id)).unwrap();
        std::fs::write(folder.join(id).join("plugin.toml"), text).unwrap();
        std::fs::write(folder.join(id).join("it"), "#!/bin/sh\n").unwrap();
    }

    const GOOD: &str =
        "api = 2\ntype = \"program\"\nname = \"Good\"\nnames = { hu = \"Jó\" }\nfile = \"it\"\n\
        [[action]]\nid = \"a\"\nlabel = \"Do it\"\n";

    #[test]
    fn ours_are_on_and_foreign_ones_off() {
        let (user, program) = (folder("user"), folder("program"));
        put(&user, "foreign", GOOD);
        put(&program, RECORDER, &GOOD.replace("[[action]]\nid = \"a\"\nlabel = \"Do it\"\n", "[recorder]\n"));
        let found = all_in(&[user.clone(), program.clone()], std::slice::from_ref(&program));
        assert_eq!(
            found.iter().map(|one| (one.id.as_str(), one.own)).collect::<Vec<_>>(),
            [("foreign", false), (RECORDER, true)]
        );
        let mut switched = Switched::default();
        assert_eq!(found.iter().map(|one| one.is_on(&switched)).collect::<Vec<_>>(), [false, true]);
        switched = Switched { on: vec!["foreign".into()], off: vec![RECORDER.into()] };
        assert_eq!(found.iter().map(|one| one.is_on(&switched)).collect::<Vec<_>>(), [true, false]);
        let plugin = found[0].plugin.as_ref().unwrap();
        assert_eq!(
            (in_language(&plugin.names, &plugin.name, "hu"), in_language(&plugin.names, &plugin.name, "de")),
            ("Jó", "Good")
        );
        // Somebody puts another one with the name of ours into the folder of the user: it is not switched on by itself.
        put(&user, RECORDER, GOOD);
        let found = all_in(&[user.clone(), program.clone()], std::slice::from_ref(&program));
        assert!(!found[1].own && !found[1].is_on(&Switched::default()));
        for folder in [user, program] {
            std::fs::remove_dir_all(folder).unwrap();
        }
    }

    /// It lies among ours in the packages, and is off until the user switches it on.
    #[test]
    fn the_example_is_off_at_first() {
        let program = folder("example");
        put(&program, RECORDER, GOOD);
        put(&program, "example-film-card", GOOD);
        let found = all_in(std::slice::from_ref(&program), std::slice::from_ref(&program));
        let on = |switched: &Switched| found.iter().map(|one| one.is_on(switched)).collect::<Vec<_>>();
        assert_eq!(on(&Switched::default()), [false, true]);
        assert_eq!(on(&Switched { on: vec!["example-film-card".into()], off: Vec::new() }), [true, true]);
        std::fs::remove_dir_all(program).unwrap();
        // The one in the packages is that kind of plugin, and it can be read.
        let text = include_str!("../plugins/example-film-card/plugin.toml");
        let plugin: Plugin = toml::from_str(text).unwrap();
        assert!(plugin.kind == Kind::Program && plugin.api == PROGRAM_API && plugin.actions.len() == 2);
        // Every exe of ours tells Windows what it is (plugins/build.rs).
        for about in [
            include_str!("../plugins/recorder/Cargo.toml"),
            include_str!("../plugins/cutter/Cargo.toml"),
            include_str!("../plugins/cast/Cargo.toml"),
            include_str!("../plugins/remote/Cargo.toml"),
            include_str!("../plugins/example-film-card/Cargo.toml"),
        ] {
            assert!(about.contains("build = \"../build.rs\""), "{about}");
        }
    }

    #[test]
    fn what_cannot_be_used_says_why() {
        let all = folder("wrong");
        let wrong = |text: &str| {
            put(&all, "one", text);
            read(&all.join("one")).unwrap_err()
        };
        assert!(wrong(&GOOD.replace("api = 2", "api = 1")).contains("api = 1 (this program: 2)"));
        assert!(wrong(&GOOD.replace("\"program\"", "\"library\"")).contains("api = 2 (this program: 1)"));
        assert!(wrong(&GOOD.replace("\"it\"", "\"../it\"")).contains("file ="));
        assert!(wrong(&GOOD.replace("\"it\"", "\"gone\"")).contains("not found"));
        assert!(wrong(&GOOD.replace("file =", "systems = [\"plan9\"]\nfile =")).contains("plan9"));
        assert!(wrong("api = 2\ntype = \"program\"\nname = \"x\"\nfile = \"it\"\n").contains("[[action]]"));
        assert!(wrong("not toml at all").len() > 3);
        std::fs::remove_dir_all(all).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_talked_with() {
        use std::os::unix::fs::PermissionsExt;
        let all = folder("talk");
        put(&all, "one", GOOD);
        let script = all.join("one/it");
        let run_it = |body: &str, stop: bool| {
            std::fs::write(&script, format!("#!/bin/sh\nread line\n{body}\n")).unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            let (plugin, mut seen) = (read(&all.join("one")).unwrap(), Vec::new());
            let media = Media { file: "/a b.mkv".into(), position: 1.5 };
            let given =
                run(&plugin, "a", &media, &mut |part| seen.push(part), &Arc::new(AtomicBool::new(stop)));
            (given, seen)
        };
        // (What is not a message and what a later version may say is left out.)
        let (given, seen) = run_it(
            r#"echo 'loading'; echo '{"type":"progress","value":0.5}'; echo '{"type":"later"}'
            printf '{"type":"text","text":"%s"}\n{"type":"done"}\n' "$(echo "$line" | tr '"' "'")""#,
            false,
        );
        assert_eq!(seen, [0.5]);
        assert_eq!(
            given.unwrap().text.as_deref(),
            Some("{'type':'run','action':'a','path':'/a b.mkv','position':1.5}")
        );
        let failed = run_it(r#"echo '{"type":"failed","reason":"no disk"}'"#, false).0;
        assert_eq!(failed, Err("no disk".into()));
        assert!(run_it("exit 3", false).0.unwrap_err().contains("without an answer"));
        let cancelled = run_it(r#"read cancel; echo '{"type":"cancelled"}'"#, true).0;
        assert_eq!(cancelled, Err(String::new()));
        std::fs::remove_dir_all(all).unwrap();
    }
}
