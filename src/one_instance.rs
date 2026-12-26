//! One window: a second start hands its files to the program that already runs, and ends. (From ExoImageViewer,
//! src/single_instance.rs.) Linux: a Unix socket in XDG_RUNTIME_DIR, a folder that only the user can reach. Windows: a port on
//! 127.0.0.1, and a random word in a file in the own folder of the user.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

pub enum Claim {
    /// This is the first program: it listens for later starts.
    Primary(Listener),
    /// Another program runs and got the file: this one ends.
    Handed,
    /// Neither worked (no runtime folder, ...): just run as usual.
    Alone,
}

/// One line: "show", or "open" with the files, a tab before each of them.
fn message(files: &[String]) -> String {
    let mut text = String::from(if files.is_empty() { "show" } else { "open" });
    for file in files {
        text.push('\t');
        // The other program may have been started in another folder. (An address is no file.)
        let whole = if file.contains("://") { None } else { std::path::absolute(file).ok() };
        text += &whole.map_or_else(|| file.clone(), |path| path.to_string_lossy().into_owned());
    }
    text + "\n"
}

/// The files of a message; an empty list: only show the window. `None`: not one of ours.
pub fn parse(line: &str) -> Option<Vec<String>> {
    let mut words = line.trim_end_matches(['\r', '\n']).split('\t');
    match words.next() {
        Some("show") => Some(Vec::new()),
        Some("open") => Some(words.filter(|word| !word.is_empty()).map(String::from).collect()),
        _ => None,
    }
}

/// Reads one message (at most 1 MiB) from a connection.
fn read_message(stream: impl Read) -> Option<String> {
    let mut line = String::new();
    BufReader::new(stream.take(1 << 20)).read_line(&mut line).ok()?;
    Some(line)
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::os::unix::net::{UnixListener, UnixStream};

    pub struct Listener {
        listener: UnixListener,
    }

    pub fn default_dir() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
    }

    pub fn claim_in(dir: &Path, files: &[String]) -> Claim {
        let user = std::env::var("USER").unwrap_or_default();
        let path = dir.join(format!("exomotion-{user}.sock"));
        if let Ok(mut stream) = UnixStream::connect(&path) {
            if stream.write_all(message(files).as_bytes()).is_ok() {
                return Claim::Handed;
            }
        }
        // Nobody answers: a socket file left by a crashed program.
        let _ = std::fs::remove_file(&path);
        match UnixListener::bind(&path) {
            Ok(listener) => Claim::Primary(Listener { listener }),
            Err(_) => Claim::Alone,
        }
    }

    impl Listener {
        pub fn incoming(self, mut handle: impl FnMut(String)) {
            for stream in self.listener.incoming().flatten() {
                if let Some(line) = read_message(stream) {
                    handle(line);
                }
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::hash::{BuildHasher, Hasher};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::time::Duration;

    pub struct Listener {
        listener: TcpListener,
        token: String,
    }

    pub fn default_dir() -> PathBuf {
        directories::BaseDirs::new()
            .map(|dirs| dirs.data_local_dir().join("exomotion"))
            .unwrap_or_else(std::env::temp_dir)
    }

    fn random_token() -> String {
        let a = std::collections::hash_map::RandomState::new().build_hasher().finish();
        let mut b = std::collections::hash_map::RandomState::new().build_hasher();
        b.write_u128(
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),
        );
        b.write_u32(std::process::id());
        format!("{a:016x}{:016x}", b.finish())
    }

    pub fn claim_in(dir: &Path, files: &[String]) -> Claim {
        let info = dir.join("instance.txt");
        if let Some((port, token)) = std::fs::read_to_string(&info).ok().and_then(|text| {
            let (port, token) = text.trim().split_once(' ')?;
            Some((port.parse::<u16>().ok()?, token.to_string()))
        }) {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) {
                super::super::integrate::let_others_come_forward();
                if stream.write_all(format!("{token}\t{}", message(files)).as_bytes()).is_ok() {
                    return Claim::Handed;
                }
            }
        }
        let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else { return Claim::Alone };
        let Ok(addr) = listener.local_addr() else { return Claim::Alone };
        let token = random_token();
        if std::fs::create_dir_all(dir).is_err()
            || std::fs::write(&info, format!("{} {token}", addr.port())).is_err()
        {
            return Claim::Alone;
        }
        Claim::Primary(Listener { listener, token })
    }

    impl Listener {
        pub fn incoming(self, mut handle: impl FnMut(String)) {
            for stream in self.listener.incoming().flatten() {
                let Some(line) = read_message(stream) else { continue };
                // Only starts of this user know the token.
                if let Some(rest) = line.strip_prefix(&format!("{}\t", self.token)) {
                    handle(rest.to_string());
                }
            }
        }
    }
}

pub use imp::Listener;

/// Tries to hand the files to a running program; otherwise this program becomes the one that listens.
pub fn claim(files: &[String]) -> Claim {
    imp::claim_in(&imp::default_dir(), files)
}

impl Listener {
    /// Serves later starts on a background thread: `on_start` gets the file of each (None = no file given).
    pub fn serve(self, on_start: impl Fn(Option<PathBuf>) + Send + 'static) {
        let spawned = std::thread::Builder::new().name("single-instance".into()).spawn(move || {
            self.incoming(|line| {
                if let Some(file) = parse(&line) {
                    on_start(file);
                }
            })
        });
        if let Err(err) = spawned {
            eprintln!("exomotion: cannot listen for other starts: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_back_as_they_were() {
        let files = ["/a/Őszi film 100%.mkv".to_string(), "https://example.org/x".into()];
        if cfg!(unix) {
            assert_eq!(parse(&message(&files)), Some(files.to_vec()));
        }
        assert_eq!(parse(&message(&[])), Some(Vec::new()));
        assert_eq!(parse("GET / HTTP/1.1"), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_second_one_hands_its_files_over() {
        let folder = std::env::temp_dir().join(format!("exomotion-one-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let Claim::Primary(listener) = imp::claim_in(&folder, &[]) else { panic!("not the first one") };
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || listener.incoming(|line| send.send(parse(&line)).unwrap()));
        assert!(matches!(imp::claim_in(&folder, &["/a.mkv".into()]), Claim::Handed));
        assert_eq!(receive.recv().unwrap(), Some(vec!["/a.mkv".to_string()]));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
