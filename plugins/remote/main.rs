//! The remote control, a program of its own: gives a page to the browser of a phone and tells ExoMotion what is pressed there.
//! (docs/plugins.md, "Remote control") Only for the own network, and usually only with a code.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod qr;
#[path = "../../src/small_http.rs"]
mod small_http;
#[path = "../../src/talk.rs"]
mod talk;
#[path = "../../src/talk_remote.rs"]
mod talk_remote;

use small_http::{answer, is_near, own_address, read, Request};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use talk_remote::{Answer, Order, Pressed, State};

fn say(answer: &Answer) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
}

/// So many wrong codes, then this device has to wait.
const WRONG: usize = 5;
const WAIT: Duration = Duration::from_secs(60);
/// Connections at the same time.
const MOST: usize = 32;

#[derive(Default)]
struct Shared {
    code: String,
    state: State,
    /// Wrong codes of each device, and when the last one came.
    wrong: BTreeMap<IpAddr, (usize, Option<Instant>)>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// "%C5%91" → "ő": headers are only for simple letters.
fn plain(text: &str) -> String {
    let (mut all, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((first, after)) = rest.split_first() {
        let hex = after.get(..2).and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        match (first, hex) {
            (b'%', Some(byte)) => {
                all.push(byte);
                rest = &after[2..];
            }
            _ => {
                all.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&all).into_owned()
}

/// Takes as long for every wrong code: the time does not tell how much of it was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

/// Only an address with numbers: a page from elsewhere that lets its own name point to this computer has another one.
fn named_by_number(host: &str) -> bool {
    host.parse::<SocketAddr>().is_ok() || host.parse::<IpAddr>().is_ok()
}

/// Everything that is given out. The status, the kind and the text; and what was pressed.
fn respond(
    request: &Request,
    from: IpAddr,
    shared: &mut Shared,
) -> (&'static str, &'static str, String, Option<Pressed>) {
    let text = |status, text: &str| (status, "text/plain; charset=utf-8", text.to_string(), None);
    if !is_near(from) || !named_by_number(request.header("host")) {
        return text("403 Forbidden", "");
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => {
            return ("200 OK", "text/html; charset=utf-8", include_str!("page.html").into(), None)
        }
        ("GET", "/style.css") => {
            return ("200 OK", "text/css; charset=utf-8", include_str!("style.css").into(), None)
        }
        ("GET", "/script.js") => {
            return ("200 OK", "text/javascript; charset=utf-8", include_str!("script.js").into(), None)
        }
        ("GET", "/state") | ("POST", "/do") => {}
        _ => return text("404 Not Found", ""),
    }
    // (A page from elsewhere cannot send this header.)
    if request.header("x-exo") != "1" {
        return text("403 Forbidden", "");
    }
    if !shared.code.is_empty() {
        let (wrong, last) = shared.wrong.get(&from).copied().unwrap_or_default();
        let waits = last.is_some_and(|last| last.elapsed() < WAIT);
        if wrong >= WRONG && waits {
            return text("429 Too Many Requests", "");
        }
        let code = plain(request.header("x-exo-code"));
        if !same(&code, &shared.code) {
            // (A phone that does not know a code yet is no attempt.)
            if !code.is_empty() {
                let wrong = if waits { wrong + 1 } else { 1 };
                shared.wrong.insert(from, (wrong, Some(Instant::now())));
            }
            return text("401 Unauthorized", "");
        }
        shared.wrong.remove(&from);
    }
    if request.method == "GET" {
        return ("200 OK", "application/json", talk::pack(&shared.state), None);
    }
    match talk::unpack::<Pressed>(&request.body) {
        Some(pressed) => ("200 OK", "application/json", "{}".into(), Some(pressed)),
        None => text("400 Bad Request", ""),
    }
}

/// Nothing from elsewhere is loaded, and no other page can put this one into itself.
const SAFE: &str = "Content-Security-Policy: default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n";

fn serve(mut stream: TcpStream, shared: &Mutex<Shared>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let Ok(from) = stream.peer_addr() else { return };
    let Some(request) = read(&stream) else { return };
    let (status, kind, body, pressed) = respond(&request, from.ip(), &mut lock(shared));
    if let Some(pressed) = pressed {
        say(&Answer::Pressed(pressed));
    }
    let _ = answer(&mut stream, status, kind, SAFE, body.as_bytes());
}

fn start(port: u16, code: &str, shared: &Arc<Mutex<Shared>>) -> Result<(), String> {
    let listener =
        TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|err| format!("{port}: {err}"))?;
    let own = own_address(Ipv4Addr::new(192, 168, 255, 255).into()).ok_or("no network")?;
    let shared = shared.clone();
    std::thread::spawn(move || {
        let now = Arc::new(AtomicUsize::new(0));
        for stream in listener.incoming().flatten() {
            if now.fetch_add(1, Ordering::Relaxed) >= MOST {
                now.fetch_sub(1, Ordering::Relaxed);
                continue;
            }
            let (shared, now) = (shared.clone(), now.clone());
            std::thread::spawn(move || {
                serve(stream, &shared);
                now.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    let address = format!("http://{}/", SocketAddr::new(own, port));
    let safe: String =
        code.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() {
                    (byte as char).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect();
    let picture = qr::code(&if code.is_empty() { address.clone() } else { format!("{address}#{safe}") })
        .unwrap_or_default();
    say(&Answer::Listens { address, picture });
    Ok(())
}

fn main() {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut listens = false;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        // (What it does not know is left out.)
        match talk::unpack::<Order>(&line) {
            Some(Order::Start { port, code }) if !listens => {
                lock(&shared).code.clone_from(&code);
                match start(port, &code, &shared) {
                    Ok(()) => listens = true,
                    Err(reason) => say(&Answer::Failed { reason }),
                }
            }
            Some(Order::State(state)) => lock(&shared).state = state,
            // Its end is also the end of the page: ExoMotion starts it anew for another code.
            Some(Order::Stop) => return,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
        let mut all: BTreeMap<String, String> =
            BTreeMap::from([("host".into(), "10.0.0.2:8010".into()), ("x-exo".into(), "1".into())]);
        all.extend(headers.iter().map(|(name, value)| (name.to_string(), value.to_string())));
        Request { method: method.into(), path: path.into(), headers: all, body: body.into() }
    }

    #[test]
    fn only_with_the_code() {
        let near: IpAddr = "10.0.0.9".parse().unwrap();
        let mut shared = Shared { code: "őz 12".into(), ..Shared::default() };
        let mut status =
            |request: &Request, from: IpAddr| respond(request, from, &mut shared).0[..3].to_string();
        let good = [("x-exo-code", "%C5%91z%2012")];
        assert_eq!(status(&request("GET", "/", &[], ""), near), "200");
        assert_eq!(status(&request("GET", "/state", &[], ""), near), "401");
        assert_eq!(status(&request("GET", "/state", &good, ""), near), "200");
        assert_eq!(status(&request("GET", "/state", &good, ""), "8.8.8.8".parse().unwrap()), "403");
        assert_eq!(
            status(&request("GET", "/state", &[good[0], ("host", "evil.example:8010")], ""), near),
            "403"
        );
        assert_eq!(status(&request("GET", "/state", &[good[0], ("x-exo", "")], ""), near), "403");
        assert_eq!(status(&request("GET", "/../Cargo.toml", &good, ""), near), "404");
        for _ in 0..WRONG {
            assert_eq!(status(&request("GET", "/state", &[("x-exo-code", "1")], ""), near), "401");
        }
        // Now even the right one has to wait; another phone does not.
        assert_eq!(status(&request("GET", "/state", &good, ""), near), "429");
        assert_eq!(status(&request("GET", "/state", &good, ""), "10.0.0.8".parse().unwrap()), "200");
    }

    #[test]
    fn what_is_pressed() {
        let near: IpAddr = "10.0.0.9".parse().unwrap();
        let mut shared = Shared::default();
        let mut pressed = |body: &str| respond(&request("POST", "/do", &[], body), near, &mut shared).3;
        assert_eq!(pressed(r#"{"do":"jump","value":-10}"#), Some(Pressed::Jump { value: -10.0 }));
        assert_eq!(pressed(r#"{"do":"full-screen"}"#), Some(Pressed::FullScreen));
        assert_eq!((pressed(r#"{"do":"format-disk"}"#), pressed("no")), (None, None));
    }
}
