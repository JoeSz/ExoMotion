//! Gives out one file, and only to the device that plays it: under an address that nobody can guess.
use crate::media::command;
use crate::small_http::{answer, begin, read, Request};
use std::fs::File;
use std::io::{Read, Result, Seek, SeekFrom, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Source {
    /// Any part of it can be asked for.
    File(PathBuf),
    /// ffmpeg makes it while it is read: the program, its words, and where it runs.
    Made(String, Vec<String>, PathBuf),
}

#[derive(Clone, Debug)]
pub struct Given {
    /// A part of the address.
    pub secret: String,
    pub to: IpAddr,
    pub kind: String,
    pub source: Source,
    /// Subtitles as WebVTT are made in the same way.
    pub subtitles: Option<Source>,
}

pub struct Server {
    pub port: u16,
    given: Arc<Mutex<Option<Given>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn secret() -> String {
    let mut bytes = [0; 16];
    let random = ring::rand::SystemRandom::new();
    // (Without random numbers nothing is given out.)
    ring::rand::SecureRandom::fill(&random, &mut bytes).expect("random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// "bytes=5-", "bytes=5-9", "bytes=-4": from where to where (both belong to it).
fn range(text: &str, length: u64) -> Option<(u64, u64)> {
    let (from, to) = text.strip_prefix("bytes=")?.split(',').next()?.trim().split_once('-')?;
    let last = length.checked_sub(1)?;
    let (from, to) = match (from, to) {
        ("", count) => (length.saturating_sub(count.parse().ok()?), last),
        (from, "") => (from.parse().ok()?, last),
        (from, to) => (from.parse().ok()?, to.parse::<u64>().ok()?.min(last)),
    };
    (from <= to).then_some((from, to))
}

/// A Chromecast asks for the subtitles as a web page does; televisions want to know how the file can be read.
fn head(source: &Source) -> String {
    let how = match source {
        Source::File(_) => "Accept-Ranges: bytes\r\ncontentFeatures.dlna.org: DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n",
        Source::Made(..) => "contentFeatures.dlna.org: DLNA.ORG_OP=00;DLNA.ORG_CI=1;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n",
    };
    format!("{how}transferMode.dlna.org: Streaming\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Range, Content-Type\r\nCache-Control: no-store\r\n")
}

fn give_file(
    stream: &mut TcpStream,
    request: &Request,
    path: &PathBuf,
    kind: &str,
    head: &str,
) -> Result<()> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let wanted = request.header("range");
    let (status, from, count) = match range(wanted, length) {
        Some((from, to)) => ("206 Partial Content", from, to - from + 1),
        None if wanted.is_empty() || length == 0 => ("200 OK", 0, length),
        None => {
            return answer(
                stream,
                "416 Range Not Satisfiable",
                kind,
                &format!("Content-Range: bytes */{length}\r\n"),
                b"",
            )
        }
    };
    let place = if status.starts_with("206") {
        format!("Content-Range: bytes {from}-{}/{length}\r\n", from + count - 1)
    } else {
        String::new()
    };
    begin(stream, status, kind, &format!("Content-Length: {count}\r\n{place}{head}"))?;
    if request.method == "GET" {
        file.seek(SeekFrom::Start(from))?;
        std::io::copy(&mut file.take(count), stream)?;
    }
    stream.flush()
}

fn give_made(
    stream: &mut TcpStream,
    request: &Request,
    source: (&str, &[String], &PathBuf),
    kind: &str,
    head: &str,
) -> Result<()> {
    begin(stream, "200 OK", kind, head)?;
    if request.method != "GET" {
        return stream.flush();
    }
    let (program, words, folder) = source;
    let mut child = command(program)
        .args(words)
        .current_dir(folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // (It is made as quick as the device reads it: when nobody reads any more, writing fails and it ends.)
    let done = child.stdout.take().map_or(Ok(0), |mut output| std::io::copy(&mut output, stream));
    let _ = child.kill();
    let _ = child.wait();
    done.and_then(|_| stream.flush())
}

fn serve(stream: &mut TcpStream, from: IpAddr, given: &Mutex<Option<Given>>) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    // (A device that is paused reads nothing for a long time.)
    stream.set_write_timeout(None)?;
    let Some(request) = read(&*stream) else { return Ok(()) };
    let given = lock(given).clone().filter(|given| given.to == from);
    let ours = given.filter(|given| {
        request.path.trim_start_matches('/').split(['/', '.']).next() == Some(given.secret.as_str())
    });
    let Some(given) = ours else { return answer(stream, "404 Not Found", "text/plain", "", b"") };
    if request.method == "OPTIONS" {
        return answer(stream, "204 No Content", "text/plain", &head(&given.source), b"");
    }
    if !["GET", "HEAD"].contains(&request.method.as_str()) {
        return answer(stream, "405 Method Not Allowed", "text/plain", "", b"");
    }
    let (source, kind) = match given.subtitles {
        Some(subtitles) if request.path.ends_with(".vtt") => (subtitles, "text/vtt".to_string()),
        _ => (given.source, given.kind),
    };
    let head = head(&source);
    match &source {
        Source::File(path) => give_file(stream, &request, path, &kind, &head),
        Source::Made(program, words, folder) => {
            give_made(stream, &request, (program, words, folder), &kind, &head)
        }
    }
}

impl Server {
    /// `own`: the address of this computer in the network of the device.
    pub fn start(own: IpAddr) -> std::result::Result<Server, String> {
        let listener = TcpListener::bind((own, 0)).map_err(|err| err.to_string())?;
        let port = listener.local_addr().map_err(|err| err.to_string())?.port();
        let given = Arc::new(Mutex::new(None));
        let shared = given.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let shared: Arc<Mutex<Option<Given>>> = shared.clone();
                std::thread::spawn(move || {
                    let from = stream.peer_addr().map(|from| from.ip());
                    // (The device may close a connection whenever it likes.)
                    let _ = from.and_then(|from| serve(&mut stream, from, &shared));
                });
            }
        });
        Ok(Server { port, given })
    }

    /// From now on only this; `None`: nothing.
    pub fn give(&self, given: Option<Given>) {
        *lock(&self.given) = given;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::small_http::ask;

    #[test]
    fn ranges() {
        assert_eq!(
            (range("bytes=0-", 10), range("bytes=2-5", 10), range("bytes=-3", 10)),
            (Some((0, 9)), Some((2, 5)), Some((7, 9)))
        );
        assert_eq!(
            (range("bytes=8-99", 10), range("bytes=10-", 10), range("", 10), range("bytes=0-", 0)),
            (Some((8, 9)), None, None, None)
        );
    }

    #[test]
    fn only_this_file_and_only_for_the_device() {
        let own: IpAddr = "127.0.0.1".parse().unwrap();
        let path = std::env::temp_dir().join(format!("exomotion-serve-{}", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let server = Server::start(own).unwrap();
        let get = |path: &str, head: &str| {
            ask("GET", &format!("http://127.0.0.1:{}{path}", server.port), head, "").unwrap()
        };
        assert_eq!(get("/", "").0, 404);
        let given = Given {
            secret: secret(),
            to: own,
            kind: "video/mp4".into(),
            source: Source::File(path.clone()),
            subtitles: None,
        };
        let address = format!("/{}.mp4", given.secret);
        server.give(Some(given.clone()));
        assert_eq!(get(&address, ""), (200, "0123456789".into()));
        assert_eq!(get(&address, "Range: bytes=3-5\r\n"), (206, "345".into()));
        assert_eq!(get(&address, "Range: bytes=30-\r\n").0, 416);
        assert_eq!(get("/../../etc/passwd", "").0, 404);
        server.give(Some(Given { to: "127.0.0.2".parse().unwrap(), ..given }));
        assert_eq!(get(&address, "").0, 404);
        server.give(None);
        assert_eq!(get(&address, "").0, 404);
        assert_ne!(secret(), secret());
        std::fs::remove_file(path).unwrap();
    }
}
