//! Addresses instead of files, and the programs that are needed for the pages of video sites: yt-dlp, and Deno or Node for it. They are
//! those of the system: they do not come with ExoMotion, because they have to be new.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const PROTOCOLS: [&str; 13] =
    ["http", "https", "rtsp", "rtsps", "rtmp", "rtmps", "rtp", "srt", "udp", "tcp", "mms", "mmsh", "ftp"];
/// yt-dlp itself complains after so many days.
const OLD: i64 = 90;
/// From these on yt-dlp can use them (its wiki, page EJS, 2026-12).
const DENO: [u32; 3] = [2, 3, 0];
const NODE: [u32; 3] = [22, 0, 0];

pub fn is_address(file: &str) -> bool {
    file.contains("://")
}

/// What was typed or pasted, as an address; `None`: it is none.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) || text.starts_with('-') {
        return None;
    }
    if let Some((protocol, rest)) = text.split_once("://") {
        let known = PROTOCOLS.contains(&protocol.to_lowercase().as_str());
        return (known && !rest.is_empty()).then(|| text.into());
    }
    // "youtube.com/watch?v=..." as browsers show it.
    let host = text.split(['/', '?', '#', ':']).next().unwrap_or_default();
    let last = host.rsplit_once('.').map(|(_, last)| last).unwrap_or_default();
    let is_host = last.len() >= 2 && last.chars().all(char::is_alphabetic) && !host.contains('\\');
    (is_host && !Path::new(text).exists()).then(|| format!("https://{text}"))
}

/// A page that yt-dlp has to look into, as far as its address tells; the others mpv opens itself.
pub fn is_page(file: &str) -> bool {
    let http = file.starts_with("http://") || file.starts_with("https://");
    let path = file.split(['?', '#']).next().unwrap_or_default();
    let after_host = path.splitn(4, '/').nth(3).unwrap_or_default();
    let endings = [&crate::files::VIDEOS[..], &crate::files::SOUND, &crate::files::LISTS, &["mpd"]].concat();
    http && !crate::files::is_one_of(after_host, &endings)
}

/// What yt-dlp is asked for. `height`: at most so many lines, 0: the best there is, -1: only the sound.
pub fn format(height: i32) -> String {
    match height {
        ..0 => "bestaudio/best".into(),
        0 => "bestvideo*+bestaudio/best".into(),
        _ => format!("bestvideo*[height<=?{height}]+bestaudio/best[height<=?{height}]/best"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Health {
    Good,
    Old,
}

/// How a program is brought up to date.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// It does it itself, with this word.
    Itself(&'static str),
    /// It belongs to somebody else, such as the package manager: this is what to type.
    Type(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub place: PathBuf,
    pub version: String,
    pub health: Health,
    pub update: Update,
}

/// What was found on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tools {
    pub yt_dlp: Option<Tool>,
    pub deno: Option<Tool>,
    pub node: Option<Tool>,
}

impl Tools {
    /// Asks the programs for their versions: that takes a second.
    pub fn find() -> Tools {
        let version = |place: &Path| run(place, &["--version"]).unwrap_or_default();
        let tool = |name: &str, is_good: &dyn Fn(&str) -> bool| {
            let place = find(name)?;
            let text = version(&place);
            // "deno 2.3.1 (stable, ...)", "v22.1.0", "2026.12.06"
            let number = text.split_whitespace().find(|word| word.contains('.')).unwrap_or_default();
            let number = number.trim_start_matches('v').to_string();
            let health = if is_good(&number) { Health::Good } else { Health::Old };
            Some(Tool { update: update(name, &place), place, version: number, health })
        };
        let today = days_now();
        Tools {
            yt_dlp: tool("yt-dlp", &|number| day_of(number).is_some_and(|day| today - day <= OLD)),
            deno: tool("deno", &|number| numbers(number) >= DENO),
            node: tool("node", &|number| numbers(number) >= NODE),
        }
    }

    /// Deno is found by yt-dlp itself, Node has to be allowed.
    fn needs_node(&self) -> bool {
        let good = |tool: &Option<Tool>| tool.as_ref().is_some_and(|tool| tool.health == Health::Good);
        // (Older ones do not know the option.)
        let knows = self.yt_dlp.as_ref().is_some_and(|tool| day_of(&tool.version) >= day_of("2025.11.12"));
        knows && !good(&self.deno) && good(&self.node)
    }

    /// For the option `ytdl-raw-options` of mpv. (Of a video in a playlist only this video.)
    pub fn raw_options(&self) -> String {
        match self.runtime_words() {
            Some(runtime) => format!("no-playlist=,js-runtimes={runtime}"),
            None => "no-playlist=".into(),
        }
    }

    /// What yt-dlp has to be told about it: Node has to be allowed, and our own Deno lies where yt-dlp does not look.
    fn runtime_words(&self) -> Option<String> {
        if self.needs_node() {
            return Some("node".into());
        }
        let deno = self.deno.as_ref().filter(|tool| tool.health == Health::Good)?;
        let own = crate::setup::folder().is_some_and(|folder| deno.place.starts_with(folder));
        own.then(|| format!("deno:{}", deno.place.display()))
    }

    /// Something that runs JavaScript: YouTube needs it.
    pub fn runtime(&self) -> Option<(&'static str, &Tool)> {
        let good = |tool: &&Tool| tool.health == Health::Good;
        let deno = || self.deno.as_ref().map(|tool| ("Deno", tool));
        let node = || self.node.as_ref().filter(good).map(|tool| ("Node", tool));
        self.deno.as_ref().filter(good).map(|tool| ("Deno", tool)).or_else(node).or_else(deno)
    }

    /// The words for saving a video with yt-dlp.
    pub fn save_words(&self, address: &str, height: i32, folder: &Path) -> Vec<String> {
        let mut words: Vec<String> =
            ["--newline", "--no-playlist", "--no-colors", "--progress"].map(String::from).into();
        words.extend(["--progress-template".into(), "download:EXO %(progress._percent_str)s".into()]);
        words.extend(["-f".into(), format(height)]);
        words.extend([
            "-o".into(),
            folder.join("%(title).150B [%(id)s].%(ext)s").to_string_lossy().into_owned(),
        ]);
        if let Some(runtime) = self.runtime_words() {
            words.extend(["--js-runtimes".into(), runtime]);
        }
        words.extend(["--".into(), address.into()]);
        words
    }
}

/// What to type to get what is missing.
pub fn install_words(yt_dlp: bool) -> String {
    let yt = if yt_dlp { "yt-dlp " } else { "" };
    if cfg!(windows) {
        let yt = if yt_dlp { "yt-dlp.yt-dlp " } else { "" };
        return format!("winget install {yt}DenoLand.Deno");
    }
    match package_manager() {
        Some("pacman") => format!("sudo pacman -S {yt}deno"),
        Some(other) => format!("sudo {other} install {yt}nodejs"),
        None => format!("{yt}deno").trim().to_string(),
    }
}

fn package_manager() -> Option<&'static str> {
    ["pacman", "dnf", "zypper", "apt"].into_iter().find(|name| Path::new("/usr/bin").join(name).is_file())
}

/// Where a program is: beside this one, where programs of the user are, or wherever the system finds it.
pub fn find(name: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut folders: Vec<PathBuf> = Vec::new();
    folders.extend(std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf())));
    // (Those that were loaded for ExoMotion are new enough; the ones of the system may be old.)
    folders.extend(crate::setup::folder());
    folders.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    if let Some(dirs) = directories::BaseDirs::new() {
        // (A program that was started from the menu of the desktop often does not know them.)
        folders.extend([".local/bin", ".deno/bin", "bin"].map(|folder| dirs.home_dir().join(folder)));
        folders.push(dirs.data_local_dir().join("Microsoft/WinGet/Links"));
    }
    // (Empty parts of PATH would mean the folder of now, where anything may lie.)
    let folders = folders.into_iter().filter(|folder| folder.is_absolute());
    folders.map(|folder| folder.join(&name)).find(|place| place.is_file())
}

/// Runs a program without a window of its own, and gives what it tells.
pub fn run(place: &Path, words: &[&str]) -> Option<String> {
    let output = command(place).args(words).output().ok()?;
    let text = if output.status.success() { output.stdout } else { [output.stdout, output.stderr].concat() };
    Some(String::from_utf8_lossy(&text).trim().to_string())
}

pub fn command(place: &Path) -> Command {
    let mut command = Command::new(place);
    command.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn update(name: &str, place: &Path) -> Update {
    let text = place.to_string_lossy().replace('\\', "/").to_lowercase();
    let size = std::fs::metadata(place).map_or(0, |meta| meta.len());
    let itself = Update::Itself(if name == "deno" { "upgrade" } else { "-U" });
    if text.contains("/winget/") {
        let id = if name == "yt-dlp" { "yt-dlp.yt-dlp" } else { "DenoLand.Deno" };
        return Update::Type(format!("winget upgrade {id}"));
    }
    if text.contains("/scoop/") {
        return Update::Type(format!("scoop update {name}"));
    }
    if text.contains("/chocolatey/") {
        return Update::Type(format!("choco upgrade {name}"));
    }
    if text.starts_with("/usr/bin/") || text.starts_with("/bin/") || text.starts_with("/usr/sbin/") {
        return Update::Type(match package_manager() {
            Some("pacman") => "sudo pacman -Syu".into(),
            Some("dnf") => format!("sudo dnf upgrade {name}"),
            Some("zypper") => format!("sudo zypper update {name}"),
            _ => format!("sudo apt install --only-upgrade {name}"),
        });
    }
    // Of Python only a small file starts it; the program that updates itself is large.
    if name == "yt-dlp" && size < 1_000_000 {
        let real = std::fs::canonicalize(place).unwrap_or_default().to_string_lossy().into_owned();
        let python = if cfg!(windows) { "python" } else { "python3" };
        return Update::Type(if real.contains("pipx") {
            "pipx upgrade yt-dlp".into()
        } else {
            format!("{python} -m pip install -U yt-dlp")
        });
    }
    itself
}

fn numbers(version: &str) -> [u32; 3] {
    let mut parts = version.split('.').map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().unwrap_or(0)
    });
    [(); 3].map(|()| parts.next().unwrap_or(0))
}

/// The day of a version such as "2026.12.06", counted from 1970.
fn day_of(version: &str) -> Option<i64> {
    let [year, month, day] = numbers(version).map(i64::from);
    if year < 2000 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // (Years that begin in March: the leap day is their last one.)
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let of_year = (153 * month + 2) / 5 + day - 1;
    Some(year * 365 + year / 4 - year / 100 + year / 400 + of_year - 719_468)
}

fn days_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64 / 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_an_address() {
        let same = |text: &str| assert_eq!(address(text).as_deref(), Some(text));
        same("https://example.org/a?b=c");
        same("rtsp://192.168.1.5:554/live");
        assert_eq!(address(" youtube.com/watch?v=x \n").as_deref(), Some("https://youtube.com/watch?v=x"));
        for wrong in
            ["", "hello", "two words.com", "file:///etc/passwd", "-x.com", "a.b", "https://", "C:\\a.mkv"]
        {
            assert_eq!(address(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn pages_and_files_on_the_web() {
        assert!(is_page("https://www.youtube.com/watch?v=x"));
        assert!(is_page("https://example.org"));
        assert!(!is_page("https://example.org/film.mp4?token=1"));
        assert!(!is_page("https://example.org/live/index.m3u8"));
        assert!(!is_page("rtsp://camera/live") && !is_page("/home/a/film"));
    }

    #[test]
    fn days_of_versions() {
        assert_eq!(day_of("1970.01.01"), None);
        assert_eq!(day_of("2000.03.01"), Some(11_017));
        assert_eq!(day_of("2026.12.26").unwrap() - day_of("2026.09.27").unwrap(), 90);
        assert_eq!(day_of("2024.03.01").unwrap() - day_of("2024.02.28").unwrap(), 2);
        // A nightly one.
        assert_eq!(day_of("2026.12.06.232933"), day_of("2026.12.06"));
        assert_eq!(day_of("unknown"), None);
        assert!(numbers("2.10.0") > numbers("2.3.0"));
    }

    #[test]
    fn node_only_when_there_is_no_deno() {
        let tool = |version: &str, health| {
            Some(Tool { place: "/x".into(), version: version.into(), health, update: Update::Itself("-U") })
        };
        let mut tools = Tools { yt_dlp: tool("2026.12.06", Health::Good), ..Tools::default() };
        assert_eq!((tools.raw_options().as_str(), tools.runtime()), ("no-playlist=", None));
        tools.node = tool("22.1.0", Health::Good);
        assert_eq!(tools.raw_options(), "no-playlist=,js-runtimes=node");
        assert_eq!(tools.runtime().unwrap().0, "Node");
        tools.deno = tool("2.4.0", Health::Good);
        assert_eq!(tools.raw_options(), "no-playlist=");
        assert_eq!(tools.runtime().unwrap().0, "Deno");
        // An address can never be taken for an option.
        let words = tools.save_words("https://example.org/a", 720, Path::new("/v"));
        assert_eq!(&words[words.len() - 2..], ["--", "https://example.org/a"]);
        assert!(words.contains(&format(720)) && !words.contains(&"--js-runtimes".to_string()));
    }

    #[test]
    fn who_updates_it() {
        assert_eq!(
            update("yt-dlp", Path::new("C:\\Users\\a\\WinGet\\Links\\yt-dlp.exe")),
            Update::Type("winget upgrade yt-dlp.yt-dlp".into())
        );
        assert_eq!(update("deno", Path::new("/home/a/.deno/bin/deno")), Update::Itself("upgrade"));
        assert!(matches!(update("yt-dlp", Path::new("/usr/bin/yt-dlp")), Update::Type(_)));
    }
}
