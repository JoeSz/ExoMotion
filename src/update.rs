//! Is there a newer version? GitHub is asked for the latest release, only when the user presses the button in the "About" window. "Update now"
//! loads the file of the release that fits this program (the AppImage, or an archive with the program, its plugins and skins), compares its
//! SHA-256 with the one GitHub names, starts it once with --version, and only then puts it in the place of the old one. Whatever goes wrong
//! before that: the old program stays as it was. (From ExoImageViewer, src/update.rs.)
//!
//! No helper program is needed for that: on Linux a file in use can be replaced (what runs keeps the old one until it ends), on Windows it can
//! be renamed.
use crate::integrate::{program_file, running_file};
use crate::setup::{agent, load_to, USER_AGENT};
use crate::web::command;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The page of the project.
pub const PROJECT: &str = env!("CARGO_PKG_REPOSITORY");
/// The error of `install` when the system does not let the new program run.
pub const DOES_NOT_START: &str = "does not start";
const GITHUB: &str = "https://github.com/";
const NOT_COMPLETE: &str = "archive: not complete";
/// No file of ours is that big.
const LARGEST: u64 = 1 << 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Its web page.
    pub page: String,
    /// What can replace this program; `None`: only the page (own builds, a folder that only the system may change).
    pub file: Option<Download>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub name: String,
    pub address: String,
    pub size: u64,
    /// SHA-256, 64 hex digits
    pub sum: String,
}

/// What this program is, and so which file of a release replaces it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Windows,
    /// Linux: the program with its folders beside it.
    Folder,
    AppImage,
    /// Not made by a release, or a system without one.
    Other,
}

impl Kind {
    fn of(own: &Path, running: &Path) -> Kind {
        if cfg!(all(windows, target_arch = "x86_64")) {
            return Kind::Windows;
        }
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return Kind::Other;
        }
        if own != running {
            Kind::AppImage
        } else if own.with_file_name("plugins").join("recorder/plugin.toml").is_file() {
            Kind::Folder
        } else {
            Kind::Other
        }
    }

    /// The names that .github/workflows/build.yml gives the files.
    fn file_name(self, version: &str) -> Option<String> {
        let ending = match self {
            Kind::Windows => "windows-x86_64.zip",
            Kind::Folder => "linux-x86_64.tar.gz",
            Kind::AppImage => "linux-x86_64.AppImage",
            Kind::Other => return None,
        };
        Some(format!("exomotion-{version}-{ending}"))
    }
}

/// The latest release if it is newer than this program. Waits for the network: not on the thread of the window.
pub fn newer() -> Result<Option<Release>, String> {
    let project = PROJECT.strip_prefix(GITHUB).ok_or("not a GitHub project")?;
    let answer = agent()
        .get(format!("https://api.github.com/repos/{project}/releases/latest"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .call();
    let text = match answer {
        Ok(answer) => answer.into_body().read_to_string().map_err(|err| err.to_string())?,
        // There is no release.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(err) => return Err(format!("api.github.com: {err}")),
    };
    let own = program_file();
    let mut release =
        parse(&text, PROJECT, Kind::of(&own, &running_file())).ok_or("api.github.com: unknown answer")?;
    release.file = release.file.filter(|_| can_replace(&own));
    // (For trials: as if this were an older version.)
    let own = std::env::var("EXOMOTION_TRY_VERSION").unwrap_or_else(|_| VERSION.into());
    Ok(is_newer(&own, &release.version).then_some(release))
}

/// Whether files can be made in the folder of the program (not in /usr/bin, for example).
fn can_replace(own: &Path) -> bool {
    let trial = own.with_file_name(format!(".exomotion-{}.tmp", std::process::id()));
    let made = std::fs::File::create_new(&trial).is_ok();
    if made {
        let _ = std::fs::remove_file(&trial);
    }
    made
}

fn parse(answer: &str, project: &str, kind: Kind) -> Option<Release> {
    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    let version = answer.get("tag_name")?.as_str()?.trim_start_matches(['v', 'V']).to_string();
    numbers(&version)?;
    // Only a page of the project itself is opened.
    let page = answer.get("html_url").and_then(|page| page.as_str());
    let page = page.filter(|page| page.starts_with(&format!("{project}/")));
    let page = page.map_or_else(|| format!("{project}/releases/latest"), String::from);
    let file = kind.file_name(&version).and_then(|name| {
        let text = |asset: &serde_json::Value, key: &str| Some(asset.get(key)?.as_str()?.to_string());
        let assets = answer.get("assets")?.as_array()?;
        let asset = assets.iter().find(|asset| text(asset, "name").as_ref() == Some(&name))?;
        // Only files of the project itself, and only with a checksum.
        let address = text(asset, "browser_download_url")?;
        let sum = text(asset, "digest")?.strip_prefix("sha256:")?.to_lowercase();
        let size = asset.get("size")?.as_u64().filter(|size| (1..=LARGEST).contains(size))?;
        let fits = address.starts_with(&format!("{project}/releases/download/"))
            && sum.len() == 64
            && sum.bytes().all(|byte| byte.is_ascii_hexdigit());
        fits.then_some(Download { name, address, size, sum })
    });
    Some(Release { version, page, file })
}

/// "1.10.2" → [1, 10, 2]; "1.2" → [1, 2, 0]; what comes after "-" or "+" is left out.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut result = [0; 3];
    for (index, part) in version.split(['-', '+']).next()?.split('.').enumerate() {
        *result.get_mut(index)? = part.parse().ok()?;
    }
    Some(result)
}

fn is_newer(own: &str, other: &str) -> bool {
    matches!((numbers(own), numbers(other)), (Some(own), Some(other)) if other > own)
}

/// Puts the new version in the place of `own` and tells where it is now. `report`: how much is loaded, 0 to 1; less than 0: it is being
/// checked. Waits: not on the thread of the window. An empty error: stopped by the user.
pub fn install(
    own: &Path,
    file: &Download,
    version: &str,
    report: &dyn Fn(f32),
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let folder = own.parent().ok_or("no folder")?;
    forget_trials(folder);
    // Beside the old one: then taking its place is one step.
    let trial = folder.join(format!(".exomotion-{}-new", std::process::id()));
    std::fs::create_dir(&trial).map_err(|err| format!("{}: {err}", trial.display()))?;
    let result = load_and_put(own, file, version, &trial, report, stop);
    let _ = std::fs::remove_dir_all(&trial);
    result
}

/// What an update that was broken off has left there.
fn forget_trials(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(".exomotion-") && name.ends_with("-new") && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn load_and_put(
    own: &Path,
    file: &Download,
    version: &str,
    trial: &Path,
    report: &dyn Fn(f32),
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let said = |err: std::io::Error| err.to_string();
    let loaded = trial.join(&file.name);
    if load_to(&file.address, &loaded, file.size, report, stop)? != file.sum {
        return Err(format!("{}: SHA-256", file.name));
    }
    report(-1.0);
    let mut new = loaded.clone();
    if !file.name.ends_with(".AppImage") {
        // Tried together, under their real names.
        let unpacked = trial.join("exomotion");
        std::fs::create_dir(&unpacked).map_err(said)?;
        let mut archive = std::fs::File::open(&loaded).map_err(said)?;
        let (mut found, program) = if file.name.ends_with(".zip") {
            (crate::unzip::unzip_to(&mut archive, &unpacked, wanted).map_err(said)?, "exomotion.exe")
        } else {
            (untar(archive, &unpacked)?, "exomotion")
        };
        if !found.iter().any(|file| file == Path::new(program)) {
            return Err(NOT_COMPLETE.into());
        }
        new = unpacked.join(program);
        starts(&new, version)?;
        // The program itself comes last: if a step fails, the old one also runs with the new files beside it.
        found.retain(|file| file != Path::new(program));
        for file in found {
            let place = own.with_file_name(&file);
            place.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(said)?;
            put(&unpacked.join(&file), &place).map_err(|err| format!("{}: {err}", file.display()))?;
        }
    } else {
        starts(&new, version)?;
    }
    put(&new, own).map_err(said)?;
    // A name with the version in it (as it was loaded) gets the new one; any other name stays.
    let name = own.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = own.with_file_name(name.replace(VERSION, version));
    if place != own && !place.exists() && std::fs::rename(own, &place).is_ok() {
        return Ok(place);
    }
    Ok(own.to_path_buf())
}

/// Which file of an archive this is, seen from the folder of the program. `None`: nothing for there.
fn wanted(path: &str) -> Option<PathBuf> {
    let plain = |name: &&str| {
        !name.is_empty()
            && !name.starts_with('.')
            && name.chars().all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter))
    };
    let parts: Vec<&str> = path.strip_prefix("./").unwrap_or(path).split('/').collect();
    match parts[..] {
        ["exomotion", name @ ("exomotion" | "exomotion.app" | "exomotion.exe" | "README.md" | "LICENSE")] => {
            Some(name.into())
        }
        ["exomotion", "plugins" | "skins", ref rest @ ..]
            if (1..=3).contains(&rest.len()) && rest.iter().all(plain) =>
        {
            Some(parts[1..].iter().collect())
        }
        _ => None,
    }
}

/// Takes the wanted files out of a .tar.gz, nothing else that may be in it, and names them.
fn untar(archive: std::fs::File, folder: &Path) -> Result<Vec<PathBuf>, String> {
    const BLOCK: u64 = 512;
    let broken = |err: std::io::Error| format!("archive: {err}");
    let mut input = flate2::read::GzDecoder::new(archive);
    let mut found = Vec::new();
    loop {
        // One block before every file: its name, who may do what with it, its size (octal), what it is ("0": a file).
        let mut head = [0; BLOCK as usize];
        input.read_exact(&mut head).map_err(broken)?;
        // Two empty blocks are the end.
        if head.iter().all(|byte| *byte == 0) {
            return Ok(found);
        }
        let text = |from: usize, to: usize| {
            let text = head[from..to].split(|byte| *byte == 0).next().unwrap_or_default();
            String::from_utf8_lossy(text).trim().to_string()
        };
        let size = u64::from_str_radix(&text(124, 136), 8).ok().filter(|size| *size <= LARGEST);
        let size = size.ok_or(NOT_COMPLETE)?;
        let mut content = (&mut input).take(size);
        let copied = match wanted(&text(0, 100)).filter(|_| head[156] == b'0') {
            Some(file) => {
                let place = folder.join(&file);
                place.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(broken)?;
                let mut output = std::fs::File::create_new(&place).map_err(broken)?;
                let copied = std::io::copy(&mut content, &mut output).map_err(broken)?;
                #[cfg(unix)]
                if u32::from_str_radix(&text(100, 108), 8).is_ok_and(|mode| mode & 0o100 != 0) {
                    use std::os::unix::fs::PermissionsExt;
                    output.set_permissions(std::fs::Permissions::from_mode(0o755)).map_err(broken)?;
                }
                found.push(file);
                copied
            }
            None => std::io::copy(&mut content, &mut std::io::sink()).map_err(broken)?,
        };
        if copied != size {
            return Err(NOT_COMPLETE.into());
        }
        let filling = size.next_multiple_of(BLOCK) - size;
        std::io::copy(&mut (&mut input).take(filling), &mut std::io::sink()).map_err(broken)?;
    }
}

/// Lets the new program tell its version: libraries, processor and the rules of the system are fine with it then.
fn starts(program: &Path, version: &str) -> Result<(), String> {
    crate::setup::may_run(program)?;
    let refused = |_| DOES_NOT_START.to_string();
    let mut told = command(program);
    told.arg("--version").stdout(Stdio::piped()).stderr(Stdio::null());
    let began = Instant::now();
    let mut run = loop {
        match told.spawn() {
            // A program that another thread starts in this moment still holds the file that was just written.
            Err(err)
                if err.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && began.elapsed() < Duration::from_secs(3) =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => break other.map_err(refused)?,
        }
    };
    let status = loop {
        match run.try_wait().map_err(refused)? {
            Some(status) => break status,
            None if began.elapsed() > Duration::from_secs(40) => {
                let _ = run.kill();
                let _ = run.wait();
                return Err(DOES_NOT_START.into());
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let mut said = String::new();
    if let Some(mut output) = run.stdout.take() {
        let _ = output.read_to_string(&mut said);
    }
    // "ExoMotion 0.22.0"
    if status.success() && said.split_whitespace().nth(1) == Some(version) {
        Ok(())
    } else {
        Err(DOES_NOT_START.into())
    }
}

/// One file takes the place of another one, which may be in use. A running program cannot be overwritten on Windows, but it can be renamed:
/// `clean_up` removes it later.
fn put(new: &Path, place: &Path) -> std::io::Result<()> {
    if !cfg!(windows) || !place.exists() {
        return std::fs::rename(new, place);
    }
    let aside =
        place.with_file_name(format!(".{}-old", place.file_name().unwrap_or_default().to_string_lossy()));
    let _ = std::fs::remove_file(&aside);
    std::fs::rename(place, &aside)?;
    std::fs::rename(new, place).inspect_err(|_| {
        let _ = std::fs::rename(&aside, place);
    })
}

/// Windows: the old files of an update, once they are no longer in use.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn clean_up(own: &Path) {
    let Some(folder) = own.parent() else { return };
    let inside =
        |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|it| it.path());
    let old = |file: &Path| {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        name.strip_prefix('.').and_then(|name| name.strip_suffix("-old")).map(String::from)
    };
    for file in inside(folder) {
        // (Its name may have had a version in it: the new one is called otherwise.)
        if old(&file)
            .is_some_and(|name| name.starts_with("exomotion") || name == "README.md" || name == "LICENSE")
        {
            let _ = std::fs::remove_file(file);
        }
    }
    let mut folders = vec![folder.join("skins")];
    folders.extend(["plugins", "skins"].iter().flat_map(|kind| inside(&folder.join(kind))));
    folders.extend(inside(&folder.join("skins")).map(|skin| skin.join("icons")));
    for file in folders.iter().filter(|folder| folder.is_dir()).flat_map(|folder| inside(folder)) {
        // Only where the new one is there.
        if old(&file).is_some_and(|name| file.with_file_name(name).is_file()) {
            let _ = std::fs::remove_file(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SOMEBODY: &str = "https://github.com/somebody/exomotion";

    #[test]
    fn versions() {
        assert!(is_newer("0.9.9", "0.10.0") && is_newer("0.1.0", "1"));
        assert!(!is_newer("0.2.0", "0.2.0") && !is_newer("0.2.0", "0.1.9") && !is_newer("0.2", "nightly"));
        assert_eq!((numbers("1.2.3-rc1"), numbers("1.2.3.4")), (Some([1, 2, 3]), None));
        assert!(numbers(VERSION).is_some() && PROJECT.starts_with(GITHUB) && !PROJECT.ends_with('/'));
    }

    #[test]
    fn answers_of_github() {
        let page = format!("{SOMEBODY}/releases/tag/v0.3.0");
        let name = "exomotion-0.3.0-linux-x86_64.tar.gz";
        let answer = |address: &str, sum: &str| {
            format!(
                r#"{{"tag_name":"v0.3.0","html_url":"{page}","assets":[{{"name":"other"}},
                {{"name":"{name}","size":7,"digest":"sha256:{sum}","browser_download_url":"{address}/{name}"}}]}}"#
            )
        };
        let (place, sum) = (format!("{SOMEBODY}/releases/download/v0.3.0"), "Ab".repeat(32));
        let release = parse(&answer(&place, &sum), SOMEBODY, Kind::Folder).unwrap();
        assert_eq!((release.version.as_str(), &release.page), ("0.3.0", &page));
        let file = release.file.unwrap();
        assert_eq!((file.size, file.sum, file.name.as_str()), (7, "ab".repeat(32), name));
        // Another system, another place, no real checksum: only the page.
        let none = |answer: &str, kind| parse(answer, SOMEBODY, kind).unwrap().file.is_none();
        assert!(none(&answer(&place, &sum), Kind::Windows) && none(&answer(&place, &sum), Kind::Other));
        assert!(none(&answer("https://github.com/other/releases/download", &sum), Kind::Folder));
        assert!(none(&answer(&place, "12"), Kind::Folder));
        // Never the page of somebody else.
        let foreign = r#"{"tag_name":"v9","html_url":"https://example.com/"}"#;
        assert_eq!(
            parse(foreign, SOMEBODY, Kind::Other).unwrap().page,
            format!("{SOMEBODY}/releases/latest")
        );
        assert!(parse(r#"{"tag_name":"nightly"}"#, SOMEBODY, Kind::Other).is_none());
        assert!(parse("<html>", SOMEBODY, Kind::Other).is_none());
    }

    #[test]
    fn only_our_own_files() {
        let good = |path: &str| wanted(path).map(|file| file.to_string_lossy().replace('\\', "/"));
        assert_eq!(good("exomotion/exomotion").as_deref(), Some("exomotion"));
        assert_eq!(good("exomotion/exomotion.app").as_deref(), Some("exomotion.app"));
        assert_eq!(good("./exomotion/plugins/cast/cast.exe").as_deref(), Some("plugins/cast/cast.exe"));
        assert_eq!(good("exomotion/skins/suite.zip").as_deref(), Some("skins/suite.zip"));
        assert_eq!(good("exomotion/skins/a/icons/b.svg").as_deref(), Some("skins/a/icons/b.svg"));
        for bad in [
            "exomotion/",
            "exomotion/plugins/",
            "exomotion/other",
            "exomotion/plugins/../../x",
            "/etc/passwd",
            "exomotion/skins/.a/b",
            "exomotion/plugins/a:b/c",
            "exomotion/skins/a/b/c/d",
        ] {
            assert_eq!(good(bad), None, "{bad}");
        }
    }

    /// A .tar.gz with these files; those that say "#!" may be run.
    fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut all = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        for (name, content) in files {
            let mut head = [0_u8; 512];
            head[..name.len()].copy_from_slice(name.as_bytes());
            let mode: &[u8] = if content.starts_with(b"#!") { b"0000755" } else { b"0000644" };
            head[100..107].copy_from_slice(mode);
            head[124..135].copy_from_slice(format!("{:011o}", content.len()).as_bytes());
            head[156] = b'0';
            all.write_all(&head).unwrap();
            all.write_all(content).unwrap();
            all.write_all(&vec![0; content.len().next_multiple_of(512) - content.len()]).unwrap();
        }
        all.write_all(&[0; 1024]).unwrap();
        all.finish().unwrap()
    }

    fn offered(name: &str, content: &[u8]) -> Download {
        let sum = ring::digest::digest(&ring::digest::SHA256, content);
        Download {
            name: name.into(),
            address: crate::setup::serve(vec![content.to_vec()]),
            size: content.len() as u64,
            sum: sum.as_ref().iter().map(|byte| format!("{byte:02x}")).collect(),
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let all = std::fs::read_dir(folder).unwrap().flatten();
        let mut all: Vec<String> = all.map(|it| it.file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        all
    }

    #[cfg(unix)]
    #[test]
    fn the_old_one_stays_until_the_new_one_runs() {
        let folder = std::env::temp_dir().join(format!("exomotion-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("plugins/cast")).unwrap();
        std::fs::create_dir_all(folder.join(".exomotion-1-new")).unwrap();
        let own = folder.join("exomotion");
        std::fs::write(&own, "old").unwrap();
        std::fs::write(folder.join("plugins/cast/cast"), "old").unwrap();
        std::fs::write(folder.join("plugins/cast/mine.txt"), "mine").unwrap();
        let no = AtomicBool::new(false);
        let install = |own: &Path, file: &Download| install(own, file, "9.0.0", &|_| {}, &no);
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        let archive = |program: &[u8]| {
            tar(&[
                ("exomotion/plugins/cast/cast", b"new"),
                ("exomotion/../../outside", b"bad"),
                ("exomotion/exomotion", program),
            ])
        };
        let good = b"#!/bin/sh\necho ExoMotion 9.0.0\n";
        let name = "exomotion-9.0.0-linux-x86_64.tar.gz";

        // Changed on its way; does not start; another version; not complete; stopped.
        let mut changed = offered(name, &archive(good));
        changed.sum = "00".repeat(32);
        assert_eq!(install(&own, &changed), Err(format!("{name}: SHA-256")));
        for bad in [b"#!/bin/sh\nexit 1\n".as_slice(), b"#!/bin/sh\necho ExoMotion 8.0.0\n", b"nothing"] {
            assert_eq!(install(&own, &offered(name, &archive(bad))), Err(DOES_NOT_START.into()));
        }
        let half = tar(&[("exomotion/plugins/cast/cast", b"new")]);
        assert_eq!(install(&own, &offered(name, &half)), Err(NOT_COMPLETE.into()));
        let stopped =
            super::install(&own, &offered(name, &archive(good)), "9.0.0", &|_| {}, &AtomicBool::new(true));
        assert_eq!(stopped, Err(String::new()));
        assert_eq!((read("exomotion").as_str(), read("plugins/cast/cast").as_str()), ("old", "old"));
        assert_eq!(names(&folder), ["exomotion", "plugins"]);

        // All is well.
        assert_eq!(install(&own, &offered(name, &archive(good))), Ok(own.clone()));
        assert_eq!((read("exomotion").as_bytes(), read("plugins/cast/cast").as_str()), (&good[..], "new"));
        assert_eq!(read("plugins/cast/mine.txt"), "mine");
        assert_eq!(names(&folder), ["exomotion", "plugins"]);

        // One file with the version in its name.
        let image = folder.join(format!("exomotion-{VERSION}-linux-x86_64.AppImage"));
        std::fs::write(&image, "old").unwrap();
        let name = "exomotion-9.0.0-linux-x86_64.AppImage";
        assert_eq!(install(&image, &offered(name, good)), Ok(folder.join(name)));
        assert_eq!(names(&folder), ["exomotion", name, "plugins"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn old_files_go() {
        let folder = std::env::temp_dir().join(format!("exomotion-clean-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("plugins/cast")).unwrap();
        for name in [".exomotion-1.exe-old", ".other-old", "plugins/cast/.cast.exe-old"] {
            std::fs::write(folder.join(name), "old").unwrap();
        }
        clean_up(&folder.join("exomotion-2.exe"));
        // (The new one of the plugin is not there.)
        assert_eq!(names(&folder), [".other-old", "plugins"]);
        assert_eq!(names(&folder.join("plugins/cast")), [".cast.exe-old"]);
        std::fs::write(folder.join("plugins/cast/cast.exe"), "new").unwrap();
        clean_up(&folder.join("exomotion-2.exe"));
        assert_eq!(names(&folder.join("plugins/cast")), ["cast.exe"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// With the real files (tools/try-update.sh): EXO_TRY_OWN is the program that is replaced, EXO_TRY_NEW the file of the release.
    #[test]
    #[ignore = "needs the files of a release"]
    fn a_real_release() {
        let place = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
        let (own, new) = (place("EXO_TRY_OWN"), place("EXO_TRY_NEW"));
        let file = offered(&new.file_name().unwrap().to_string_lossy(), &std::fs::read(&new).unwrap());
        let version = std::env::var("EXO_TRY_VERSION").unwrap();
        // It is running while it is replaced.
        let mut running = std::env::var_os("EXO_TRY_RUN").map(|_| command(&own).spawn().unwrap());
        std::thread::sleep(Duration::from_secs(1));
        let last = std::cell::Cell::new(0.0);
        let report = |done: f32| last.set(done);
        let now = install(&own, &file, &version, &report, &AtomicBool::new(false)).unwrap();
        assert_eq!(last.get(), -1.0);
        println!("now: {}", now.display());
        starts(&now, &version).unwrap();
        if let Some(running) = &mut running {
            assert!(running.try_wait().unwrap().is_none(), "the old one has ended");
            running.kill().unwrap();
            running.wait().unwrap();
        }
        std::thread::sleep(Duration::from_millis(500));
        clean_up(&now);
        println!("beside it: {:?}", names(now.parent().unwrap()));
    }
}
