//! Other programs that ExoMotion needs for some of what it does. When one is missing, the user is asked once (src/app/setup.rs), and after the
//! yes everything happens here: loading, checking, putting it in place, or asking the package manager of the system. (The owner, 2026-12-28.)
use crate::web::{command, find, run};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const USER_AGENT: &str = concat!("ExoMotion/", env!("CARGO_PKG_VERSION"), " (desktop video player)");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    #[cfg_attr(windows, allow(dead_code))]
    Mpv,
    #[cfg_attr(windows, allow(dead_code))]
    Ffmpeg,
    YtDlp,
    Deno,
    /// With its part for PipeWire: recording under Wayland.
    GStreamer,
}

/// What is going to be done, for the question and for doing it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// "yt-dlp", or the names of the packages.
    pub name: String,
    /// "github.com/yt-dlp", or the package manager.
    pub from: String,
    /// In bytes; 0: not known.
    pub size: u64,
    /// The folder; empty: where the system puts its programs.
    pub place: String,
    way: Way,
}

#[derive(Clone, Debug, PartialEq)]
enum Way {
    /// One file from the internet, with the list of its checksum. `inside`: it is a .zip, and this is the program in it.
    Load {
        base: String,
        file: String,
        sums: String,
        inside: Option<String>,
        program: String,
    },
    /// The own loader for Windows (src/load_mpv.rs).
    #[cfg_attr(not(windows), allow(dead_code))]
    Ffmpeg,
    Packages {
        manager: &'static str,
        names: Vec<&'static str>,
    },
}

/// Programs that were loaded for ExoMotion alone.
pub fn folder() -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(crate::settings::recent()?.with_file_name("tools"));
    }
    Some(directories::BaseDirs::new()?.data_local_dir().join("exomotion/tools"))
}

fn package_manager() -> Option<&'static str> {
    if cfg!(windows) {
        return None;
    }
    ["pacman", "dnf", "zypper", "apt-get"].into_iter().find(|name| Path::new("/usr/bin").join(name).is_file())
}

/// The packages with this thing. Empty: they have none, or an old one, which is no use with websites.
fn packages(manager: &str, thing: Thing) -> &'static [&'static str] {
    match (manager, thing) {
        ("pacman", Thing::Mpv) => &["mpv"],
        ("dnf", Thing::Mpv) => &["mpv-libs"],
        (_, Thing::Mpv) => &["libmpv2"],
        ("dnf", Thing::Ffmpeg) => &["ffmpeg-free"],
        (_, Thing::Ffmpeg) => &["ffmpeg"],
        ("pacman", Thing::YtDlp) => &["yt-dlp"],
        ("pacman", Thing::Deno) => &["deno"],
        (_, Thing::YtDlp | Thing::Deno) => &[],
        ("pacman", Thing::GStreamer) => &["gstreamer", "gst-plugins-base", "gst-plugin-pipewire"],
        ("dnf", Thing::GStreamer) => &["gstreamer1", "gstreamer1-plugins-base", "pipewire-gstreamer"],
        ("zypper", Thing::GStreamer) => {
            &["gstreamer", "gstreamer-utils", "gstreamer-plugins-base", "gstreamer-plugin-pipewire"]
        }
        (_, Thing::GStreamer) => {
            &["gstreamer1.0-tools", "gstreamer1.0-plugins-base", "gstreamer1.0-pipewire"]
        }
    }
}

/// From the pages of the projects themselves; always the newest one.
fn load(thing: Thing) -> Option<Way> {
    let arm = cfg!(target_arch = "aarch64");
    match thing {
        Thing::YtDlp => {
            let file = match (cfg!(windows), arm) {
                (true, _) => "yt-dlp.exe",
                (false, true) => "yt-dlp_linux_aarch64",
                (false, false) => "yt-dlp_linux",
            };
            Some(Way::Load {
                base: "https://github.com/yt-dlp/yt-dlp/releases/latest/download".into(),
                file: file.into(),
                sums: "SHA2-256SUMS".into(),
                inside: None,
                program: if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }.into(),
            })
        }
        Thing::Deno => {
            let system = match (cfg!(windows), arm) {
                (true, _) => "x86_64-pc-windows-msvc",
                (false, true) => "aarch64-unknown-linux-gnu",
                (false, false) => "x86_64-unknown-linux-gnu",
            };
            let program = if cfg!(windows) { "deno.exe" } else { "deno" };
            Some(Way::Load {
                base: "https://github.com/denoland/deno/releases/latest/download".into(),
                file: format!("deno-{system}.zip"),
                sums: format!("deno-{system}.zip.sha256sum"),
                inside: Some(program.into()),
                program: program.into(),
            })
        }
        Thing::Ffmpeg if cfg!(windows) => Some(Way::Ffmpeg),
        _ => None,
    }
}

/// How these things can be had here. What cannot be had by itself is missing in it. Waits: the sizes are asked for.
pub fn plan(things: &[Thing]) -> Vec<Step> {
    let manager = package_manager();
    let (mut steps, mut names) = (Vec::new(), Vec::new());
    for thing in things {
        let found = manager.map(|manager| packages(manager, *thing)).unwrap_or_default();
        if !found.is_empty() {
            names.extend(found.iter().copied());
            continue;
        }
        let Some(way) = load(*thing) else { continue };
        let (name, from, size) = match &way {
            Way::Load { base, file, program, .. } => {
                let from =
                    base.trim_start_matches("https://").split('/').take(2).collect::<Vec<_>>().join("/");
                (program.trim_end_matches(".exe").to_string(), from, size_of(&format!("{base}/{file}")))
            }
            _ => ("ffmpeg".into(), "github.com/BtbN".into(), 95_000_000),
        };
        let place = folder().map(|folder| folder.to_string_lossy().into_owned()).unwrap_or_default();
        steps.push(Step { name, from, size, place, way });
    }
    if let Some(manager) = manager.filter(|_| !names.is_empty()) {
        steps.push(Step {
            name: names.join(", "),
            from: manager.into(),
            size: size_of_packages(manager, &names),
            place: String::new(),
            way: Way::Packages { manager, names },
        });
    }
    steps
}

impl Step {
    /// The system asks for the password.
    pub fn needs_password(&self) -> bool {
        matches!(self.way, Way::Packages { .. })
    }
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(6 * 3600)))
        .build()
        .into()
}

fn size_of(address: &str) -> u64 {
    let answer = agent().head(address).header("User-Agent", USER_AGENT).call();
    let size =
        answer.ok().and_then(|answer| answer.headers().get("content-length")?.to_str().ok()?.parse().ok());
    size.unwrap_or(0)
}

/// What would be loaded, with everything that these packages need.
fn size_of_packages(manager: &str, names: &[&str]) -> u64 {
    let words: Vec<&str> = match manager {
        "pacman" => vec!["-S", "--needed", "--print", "--print-format", "%s"],
        "apt-get" => vec!["install", "-y", "--print-uris"],
        _ => return 0,
    };
    let told = run(&Path::new("/usr/bin").join(manager), &[&words[..], names].concat()).unwrap_or_default();
    sizes_in(&told)
}

/// pacman: a number in each line. apt: "'http://…' name_1.deb 12345 SHA256:…".
fn sizes_in(told: &str) -> u64 {
    let size = |line: &str| match line.strip_prefix('\'') {
        Some(rest) => rest.split_whitespace().nth(2)?.parse::<u64>().ok(),
        None => line.trim().parse().ok(),
    };
    told.lines().filter_map(size).sum()
}

/// The checksum of this file in a list such as "f64c…  yt-dlp.exe". (Deno has a list of one file, in another form for Windows.)
fn sum_in(list: &str, name: &str) -> Option<String> {
    let is_sum = |word: &&str| word.len() == 64 && word.chars().all(|letter| letter.is_ascii_hexdigit());
    let of_line = |line: &str| line.split_whitespace().find(is_sum).map(str::to_lowercase);
    let named =
        list.lines().find(|line| line.split_whitespace().any(|word| word.trim_start_matches('*') == name));
    named.and_then(of_line).or_else(|| {
        let mut all = list.split_whitespace().filter(is_sum);
        all.next().filter(|_| all.next().is_none()).map(str::to_lowercase)
    })
}

/// Waits: not on the thread of the window. `report`: how much of everything is done, 0 to 1; less than 0: it is not known.
pub fn set_up(steps: &[Step], report: &dyn Fn(f32), stop: &AtomicBool) -> Result<(), String> {
    let whole = steps.iter().map(|step| step.size.max(1)).sum::<u64>() as f32;
    let mut before = 0.0;
    for step in steps {
        let share = step.size.max(1) as f32 / whole;
        let part = |done: f32| report(before + done.clamp(0.0, 1.0) * share);
        match &step.way {
            Way::Load { base, file, sums, inside, program } => {
                let folder = folder().ok_or("no folder")?;
                fetch(&folder, (base, file, sums), inside.as_deref(), program, step.size, &part, stop)?;
            }
            Way::Ffmpeg => load_ffmpeg(&part, stop)?,
            Way::Packages { manager, names } => {
                report(-1.0);
                install(manager, names)?;
            }
        }
        before += share;
    }
    report(1.0);
    Ok(())
}

#[cfg(windows)]
fn load_ffmpeg(report: &dyn Fn(f32), stop: &AtomicBool) -> Result<(), String> {
    crate::load_mpv::load_ffmpeg(report, stop)
}

#[cfg(not(windows))]
fn load_ffmpeg(_report: &dyn Fn(f32), _stop: &AtomicBool) -> Result<(), String> {
    Err("only for Windows".into())
}

fn ask(address: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    let answer = agent().get(address).header("User-Agent", USER_AGENT).call();
    answer.map_err(|err| format!("{address}: {err}"))
}

/// Loads a file and tells its SHA-256. `report`: how much is done, 0 to 1. An empty error: stopped.
pub fn load_to(
    address: &str,
    target: &Path,
    size: u64,
    report: &dyn Fn(f32),
    stop: &AtomicBool,
) -> Result<String, String> {
    let said = |err: std::io::Error| err.to_string();
    let mut input = ask(address)?.into_body().into_with_config().limit(1 << 30).reader();
    let mut output = std::fs::File::create(target).map_err(said)?;
    let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
    let (mut block, mut loaded) = (vec![0; 1 << 16], 0_u64);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let read = input.read(&mut block).map_err(said)?;
        if read == 0 {
            break;
        }
        output.write_all(&block[..read]).map_err(said)?;
        sum.update(&block[..read]);
        loaded += read as u64;
        report(loaded as f32 / size.max(loaded).max(1) as f32);
    }
    output.sync_all().map_err(said)?;
    Ok(sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn fetch(
    folder: &Path,
    (base, file, sums): (&str, &str, &str),
    inside: Option<&str>,
    program: &str,
    size: u64,
    report: &dyn Fn(f32),
    stop: &AtomicBool,
) -> Result<(), String> {
    let said = |err: std::io::Error| err.to_string();
    let list = ask(&format!("{base}/{sums}"))?.into_body().read_to_string().map_err(|err| err.to_string())?;
    let wanted = sum_in(&list, file).ok_or_else(|| format!("{sums}: {file}"))?;
    std::fs::create_dir_all(folder).map_err(said)?;
    // Under another name until it is complete and checked.
    let trial = folder.join(format!("{file}.part"));
    let new = folder.join("new");
    let work = || -> Result<(), String> {
        let sum = load_to(&format!("{base}/{file}"), &trial, size, report, stop)?;
        if sum != wanted {
            return Err(format!("{file}: SHA-256"));
        }
        // In a folder of its own until it has shown that it runs here: the one that is there stays until then.
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).map_err(said)?;
        if let Some(inside) = inside {
            let mut packed = std::fs::File::open(&trial).map_err(said)?;
            crate::unzip::unzip(&mut packed, &new, |name| name == inside).map_err(said)?;
        } else {
            std::fs::rename(&trial, new.join(program)).map_err(said)?;
        }
        may_run(&new.join(program))?;
        let told = command(&new.join(program)).arg("--version").output();
        let told = told.map_err(|err| format!("{program}: {err}"))?;
        if !told.status.success() {
            return Err(format!("{program}: {}", String::from_utf8_lossy(&told.stderr).trim()));
        }
        std::fs::rename(new.join(program), folder.join(program)).map_err(said)
    };
    let result = work();
    let _ = std::fs::remove_file(&trial);
    let _ = std::fs::remove_dir_all(&new);
    result
}

#[cfg(unix)]
pub fn may_run(file: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).map_err(|err| err.to_string())
}

#[cfg(not(unix))]
pub fn may_run(_file: &Path) -> Result<(), String> {
    Ok(())
}

/// The words for the package manager.
fn install_words(manager: &str, names: &[&'static str]) -> Vec<&'static str> {
    let before: &[&str] = match manager {
        "pacman" => &["-S", "--needed", "--noconfirm"],
        "zypper" => &["--non-interactive", "install"],
        _ => &["-y", "install"],
    };
    [before, names].concat()
}

/// The window of the system asks for the password; this program never sees it.
fn install(manager: &str, names: &[&'static str]) -> Result<(), String> {
    let program = format!("/usr/bin/{manager}");
    let words = install_words(manager, names);
    let by_hand = format!("sudo {manager} {}", words.join(" "));
    let Some(pkexec) = find("pkexec") else { return Err(by_hand) };
    let done = command(&pkexec)
        .arg(program)
        .args(words)
        .env("LC_ALL", "C")
        .output()
        .map_err(|err| err.to_string())?;
    match done.status.code() {
        Some(0) => Ok(()),
        // The user has closed the question, or may not do this.
        Some(126) => Err(String::new()),
        Some(127) => Err(by_hand),
        _ => {
            let told = [done.stderr, done.stdout].concat();
            let told = String::from_utf8_lossy(&told);
            let line = told.lines().map(str::trim).find(|line| line.to_lowercase().starts_with("error"));
            let line = line
                .or_else(|| told.lines().map(str::trim).rfind(|line| !line.is_empty()))
                .unwrap_or(manager);
            Err(format!("{line}\n{by_hand}"))
        }
    }
}

/// A server of our own gives these answers, one after the other.
#[cfg(test)]
pub fn serve(answers: Vec<Vec<u8>>) -> String {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for answer in answers {
            let (mut stream, _) = server.accept().unwrap();
            let mut asked = [0; 2048];
            let _ = stream.read(&mut asked);
            let head =
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
            stream.write_all(&[head.as_bytes(), &answer].concat()).unwrap();
        }
    });
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        let sum = "ab".repeat(32);
        let list = format!("{}  yt-dlp\n{sum}  yt-dlp_linux\n", "00".repeat(32));
        assert_eq!(sum_in(&list, "yt-dlp_linux"), Some(sum.clone()));
        // Deno for Windows: made with PowerShell.
        let list = format!(
            "\nAlgorithm : SHA256\nHash      : {}\nPath      : D:\\a\\deno.zip\n",
            sum.to_uppercase()
        );
        assert_eq!(sum_in(&list, "deno-x86_64-pc-windows-msvc.zip"), Some(sum));
        assert_eq!(sum_in("404: Not Found", "x"), None);
        let two = format!("{}  a\n{}  b", "00".repeat(32), "11".repeat(32));
        assert_eq!(sum_in(&two, "c"), None);
    }

    #[test]
    fn sizes_and_words() {
        assert_eq!(sizes_in("1000\n24\n"), 1024);
        assert_eq!(sizes_in("Reading…\n'http://deb.debian.org/a.deb' a_1.deb 500 SHA256:1\n'http://x/b.deb' b.deb 12 MD5:2"), 512);
        assert_eq!(install_words("pacman", &["ffmpeg"]).join(" "), "-S --needed --noconfirm ffmpeg");
        assert_eq!(install_words("apt-get", &["a", "b"]).join(" "), "-y install a b");
        // Only Arch has them new enough.
        assert!(packages("apt-get", Thing::YtDlp).is_empty() && !packages("pacman", Thing::Deno).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn only_what_is_right_is_put_in_place() {
        let folder = std::env::temp_dir().join(format!("exomotion-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let program = b"#!/bin/sh\necho 2026.12.06\n".to_vec();
        let sum = ring::digest::digest(&ring::digest::SHA256, &program);
        let sum: String = sum.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        let no = AtomicBool::new(false);
        let load = |list: String, content: &[u8]| {
            let from = serve(vec![list.into_bytes(), content.to_vec()]);
            fetch(&folder, (&from, "tool_linux", "SUMS"), None, "tool", 0, &|_| {}, &no)
        };
        // Changed on its way, or broken off.
        assert_eq!(
            load(format!("{sum}  tool_linux\n"), b"#!/bin/sh\necho bad\n"),
            Err("tool_linux: SHA-256".into())
        );
        assert!(!folder.join("tool").exists() && !folder.join("tool_linux.part").exists());
        assert_eq!(load(format!("{sum}  tool_linux\n"), &program), Ok(()));
        assert_eq!(run(&folder.join("tool"), &["--version"]).as_deref(), Some("2026.12.06"));
        // The right file, but it does not run here.
        let useless = b"#!/bin/sh\necho no >&2; exit 1\n".to_vec();
        let other = ring::digest::digest(&ring::digest::SHA256, &useless);
        let other: String = other.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(load(format!("{other}  tool_linux\n"), &useless), Err("tool: no".into()));
        // The good one is still there.
        assert_eq!(run(&folder.join("tool"), &["--version"]).as_deref(), Some("2026.12.06"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
