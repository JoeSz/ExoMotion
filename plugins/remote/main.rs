//! The remote control, a program of its own: tells ExoMotion what is pressed on a phone. (docs/plugins.md, "Remote control")
//! It speaks the languages of the apps that there are for Kodi, VLC, the Music Player Daemon and Media Player Classic, and has a page
//! of its own. Only for the own network, usually only with a code, and never more than playing: no files are shown or opened.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![recursion_limit = "512"]

mod film;
mod kodi;
mod mpc;
mod mpd;
#[cfg(not(windows))]
mod own_page;
#[cfg(not(windows))]
mod qr;
#[path = "../../src/small_http.rs"]
mod small_http;
#[path = "../../src/talk.rs"]
mod talk;
#[path = "../../src/talk_remote.rs"]
mod talk_remote;
mod vlc;

use small_http::{answer, is_near, own_address, read, Request};
use std::collections::BTreeMap;
use std::io::{BufRead, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use talk_remote::{Answer, Order, Pressed, State, Ways};

fn say(answer: &Answer) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
}

/// So many wrong codes, then this device has to wait.
const WRONG: usize = 5;
const WAIT: Duration = Duration::from_secs(60);
/// Connections at the same time, for each way.
const MOST: usize = 32;
/// Where the apps look for the players. Taken already: one of the next ones.
const KODI_AND_VLC: u16 = 8080;
const MPD: u16 = 6600;
const MPC: u16 = 13579;

#[derive(Default)]
struct Shared {
    code: String,
    state: State,
    /// When it came.
    since: Option<Instant>,
    news: mpd::News,
    ways: Option<Ways>,
    /// Wrong codes of each device, and when the last one came.
    wrong: BTreeMap<IpAddr, (usize, Option<Instant>)>,
}

#[derive(Debug, PartialEq)]
enum Refused {
    Wrong,
    /// Too many wrong ones: even the right one has to wait.
    Waits,
}

impl Shared {
    /// `code`: nothing if the device gave none, which is no attempt.
    fn check(&mut self, from: IpAddr, code: Option<&str>) -> Result<(), Refused> {
        if self.code.is_empty() {
            return Ok(());
        }
        let (wrong, last) = self.wrong.get(&from).copied().unwrap_or_default();
        let waits = last.is_some_and(|last| last.elapsed() < WAIT);
        if wrong >= WRONG && waits {
            return Err(Refused::Waits);
        }
        let Some(code) = code else { return Err(Refused::Wrong) };
        if !same(code, &self.code) {
            self.wrong.insert(from, (if waits { wrong + 1 } else { 1 }, Some(Instant::now())));
            return Err(Refused::Wrong);
        }
        self.wrong.remove(&from);
        Ok(())
    }

    fn renew(&mut self, state: State) {
        let old = std::mem::replace(&mut self.state, state);
        self.news.count(&old, &self.state, self.since);
        self.since = Some(Instant::now());
    }

    /// An app says something: `what` changes the state as it will probably be, and tells what was pressed.
    fn act<T>(&mut self, what: impl FnOnce(&mut State, &mpd::News, &mut Vec<Pressed>) -> T) -> T {
        let (mut state, mut pressed) = (self.state.clone(), Vec::new());
        let answer = what(&mut state, &self.news, &mut pressed);
        if !pressed.is_empty() {
            self.renew(state);
        }
        for pressed in pressed {
            say(&Answer::Pressed(pressed));
        }
        answer
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// "%C5%91" → "ő": headers and addresses are only for simple letters.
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

/// An address with numbers, or a name of the own network (without a dot, or with ".local").
fn named_near(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    named_by_number(host) || !name.contains('.') || name.to_lowercase().ends_with(".local")
}

/// Only an address with numbers: a page from elsewhere that lets its own name point to this computer has another one.
fn named_by_number(host: &str) -> bool {
    host.parse::<SocketAddr>().is_ok() || host.parse::<IpAddr>().is_ok()
}

/// "Basic dXNlcjpwYXNz" → pass. The name before it does not matter.
fn password(header: &str) -> Option<String> {
    let (kind, text) = header.split_once(' ')?;
    if !kind.eq_ignore_ascii_case("basic") {
        return None;
    }
    let (mut all, mut bits, mut count) = (Vec::new(), 0_u32, 0);
    for letter in text.trim().trim_end_matches('=').bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (bits, count) = ((bits << 6 | u32::from(value)) & 0xff_ffff, count + 6);
        if count >= 8 {
            count -= 8;
            all.push((bits >> count) as u8);
        }
    }
    let text = String::from_utf8_lossy(&all).into_owned();
    Some(text.split_once(':')?.1.to_string()).filter(|code| !code.is_empty())
}

/// A page of another place in a browser of this network has sent it: no app does that.
fn from_a_page(request: &Request) -> bool {
    !request.header("origin").is_empty()
        || !matches!(request.header("sec-fetch-site"), "" | "none" | "same-origin")
}

const ASK: &str =
    "WWW-Authenticate: Basic realm=\"ExoMotion\", charset=\"UTF-8\"\r\nCache-Control: no-store\r\n";
const PLAIN: &str = "text/plain; charset=utf-8";

/// The apps for Kodi and those for VLC look at the same place, but for other pages.
fn kodi_or_vlc(request: &Request, from: IpAddr, shared: &mut Shared) -> (&'static str, &'static str, String) {
    if !is_near(from) || !named_near(request.header("host")) || from_a_page(request) {
        return ("403 Forbidden", PLAIN, String::new());
    }
    match shared.check(from, password(request.header("authorization")).as_deref()) {
        Err(Refused::Waits) => return ("429 Too Many Requests", PLAIN, String::new()),
        Err(Refused::Wrong) => return ("401 Unauthorized", PLAIN, String::new()),
        Ok(()) => {}
    }
    let ways = shared.ways.unwrap_or_default();
    match (request.method.as_str(), request.path.trim_end_matches('/')) {
        ("POST", "/jsonrpc") if ways.kodi => {
            let text = shared.act(|state, _, pressed| kodi::answer(&request.body, state, pressed));
            ("200 OK", "application/json", text.unwrap_or_default())
        }
        ("GET", "/jsonrpc") if ways.kodi => ("200 OK", "application/json", "{}".into()),
        ("GET", "") => ("200 OK", PLAIN, "ExoMotion".into()),
        ("GET" | "POST", path) if ways.vlc => {
            let found = shared.act(|state, _, pressed| vlc::answer(path, &request.query, state, pressed));
            found.map_or(("404 Not Found", PLAIN, String::new()), |(kind, text)| ("200 OK", kind, text))
        }
        _ => ("404 Not Found", PLAIN, String::new()),
    }
}

/// (Its apps know no code: whoever wants this way has been told.)
fn for_mpc(request: &Request, from: IpAddr, shared: &mut Shared) -> (&'static str, &'static str, String) {
    if !is_near(from) || !named_near(request.header("host")) || from_a_page(request) {
        return ("403 Forbidden", PLAIN, String::new());
    }
    let form = format!("{}&{}", request.query, request.body);
    let found = shared.act(|state, _, pressed| mpc::answer(&request.path, &form, state, pressed));
    found.map_or(("404 Not Found", PLAIN, String::new()), |(kind, text)| ("200 OK", kind, text))
}

/// One question and one answer.
fn talk_once(stream: &TcpStream) -> Option<(Request, IpAddr)> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let from = stream.peer_addr().ok()?.ip();
    Some((read(stream)?, from))
}

fn serve_kodi_and_vlc(mut stream: TcpStream, shared: &Mutex<Shared>) {
    let Some((request, from)) = talk_once(&stream) else { return };
    let (status, kind, body) = kodi_or_vlc(&request, from, &mut lock(shared));
    let head = if status.starts_with("401") { ASK } else { "Cache-Control: no-store\r\n" };
    let _ = answer(&mut stream, status, kind, head, body.as_bytes());
}

fn serve_mpc(mut stream: TcpStream, shared: &Mutex<Shared>) {
    let Some((request, from)) = talk_once(&stream) else { return };
    let (status, kind, body) = for_mpc(&request, from, &mut lock(shared));
    let _ = answer(&mut stream, status, kind, "Cache-Control: no-store\r\n", body.as_bytes());
}

#[cfg(not(windows))]
fn serve_page(mut stream: TcpStream, shared: &Mutex<Shared>) {
    let Some((request, from)) = talk_once(&stream) else { return };
    let (status, kind, body, pressed) = own_page::respond(&request, from, &mut lock(shared));
    if let Some(pressed) = pressed {
        say(&Answer::Pressed(pressed));
    }
    let _ = answer(&mut stream, status, kind, own_page::SAFE, body.as_bytes());
}

enum Heard {
    Line(String),
    Nothing,
    End,
}

/// The next line, if one comes soon.
fn hear(stream: &mut TcpStream, rest: &mut Vec<u8>) -> Heard {
    loop {
        if let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = rest.drain(..=end).collect();
            return Heard::Line(String::from_utf8_lossy(&line).trim_end().to_string());
        }
        if rest.len() > 64 * 1024 {
            return Heard::End;
        }
        let mut part = [0; 2048];
        match stream.read(&mut part) {
            Ok(0) => return Heard::End,
            Ok(count) => rest.extend_from_slice(&part[..count]),
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Heard::Nothing
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Heard::End,
        }
    }
}

/// What an app for the Music Player Daemon is told about one command.
fn for_mpd(
    line: &str,
    from: IpAddr,
    allowed: &mut bool,
    shared: &mut Shared,
) -> Result<String, (String, mpd::Problem)> {
    let words = mpd::words(line).ok_or((String::new(), (5, "Missing closing '\"'".to_string())))?;
    let command = words.first().cloned().unwrap_or_default();
    let wrong = |number: u32, text: String| Err((command.clone(), (number, text)));
    if command == "password" {
        let given = words.get(1).map(String::as_str).unwrap_or_default();
        return match shared.check(from, Some(given)) {
            Ok(()) => {
                *allowed = true;
                Ok(String::new())
            }
            Err(_) => wrong(3, "incorrect password".into()),
        };
    }
    if !*allowed && !matches!(command.as_str(), "ping" | "commands" | "notcommands") {
        return wrong(4, format!("you don't have permission for \"{command}\""));
    }
    shared
        .act(|state, news, pressed| mpd::answer(&words, state, news, pressed))
        .or_else(|(n, text)| wrong(n, text))
}

fn serve_mpd(mut stream: TcpStream, shared: &Mutex<Shared>) {
    let Ok(from) = stream.peer_addr().map(|from| from.ip()) else { return };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    if !is_near(from) || stream.write_all(mpd::GREETING.as_bytes()).is_err() {
        return;
    }
    let (begun, mut rest) = (Instant::now(), Vec::new());
    let (mut allowed, mut seen) = {
        let shared = lock(shared);
        (shared.code.is_empty(), shared.news)
    };
    // What it waits for ("idle"), and the commands that it sends as one, each with an answer of its own or not.
    let mut waits: Option<Vec<String>> = None;
    let mut several: Option<(Vec<String>, bool)> = None;
    loop {
        let heard = hear(&mut stream, &mut rest);
        let mut text = String::new();
        if let Some(wanted) = &waits {
            let now = lock(shared).news;
            let new = now.since(&seen, wanted);
            let ends = match &heard {
                Heard::Line(line) if line == "noidle" => true,
                // (Anything else is not allowed now.)
                Heard::Line(_) | Heard::End => return,
                Heard::Nothing => !new.is_empty(),
            };
            if !ends {
                continue;
            }
            text = new.iter().map(|name| format!("changed: {name}\n")).collect::<String>() + "OK\n";
            (seen, waits) = (now, None);
        } else {
            let line = match heard {
                Heard::Line(line) => line,
                Heard::Nothing if allowed || begun.elapsed() < Duration::from_secs(30) => continue,
                Heard::Nothing | Heard::End => return,
            };
            let name = line.split_whitespace().next().unwrap_or_default();
            let mut commands = Vec::new();
            let mut each = false;
            match (name, several.take()) {
                ("command_list_end", Some((all, ok))) => (commands, each) = (all, ok),
                (_, Some((mut all, ok))) => {
                    if all.len() >= 1000 {
                        return;
                    }
                    all.push(line);
                    several = Some((all, ok));
                    continue;
                }
                ("command_list_begin" | "command_list_ok_begin", None) => {
                    several = Some((Vec::new(), name == "command_list_ok_begin"));
                    continue;
                }
                ("close", None) => return,
                ("idle", None) if allowed => {
                    waits = Some(mpd::words(&line).unwrap_or_default().into_iter().skip(1).collect());
                    continue;
                }
                (_, None) => commands.push(line),
            }
            let mut wrong = false;
            for (at, line) in commands.iter().enumerate() {
                match for_mpd(line, from, &mut allowed, &mut lock(shared)) {
                    Ok(answer) => text += &(answer + if each { "list_OK\n" } else { "" }),
                    Err((command, (number, reason))) => {
                        text += &format!("ACK [{number}@{at}] {{{command}}} {reason}\n");
                        wrong = true;
                        break;
                    }
                }
            }
            if !wrong {
                text += "OK\n";
            }
        }
        if stream.write_all(text.as_bytes()).is_err() {
            return;
        }
    }
}

/// At this port, or, if somebody has it already, at one of the next ones.
fn listen(port: u16) -> Result<(TcpListener, u16), String> {
    let mut problem = String::new();
    for port in port..port.saturating_add(4) {
        match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)) {
            Ok(listener) => return Ok((listener, port)),
            Err(err) => problem = format!("{port}: {err}"),
        }
    }
    Err(problem)
}

fn welcome(listener: TcpListener, shared: &Arc<Mutex<Shared>>, serve: fn(TcpStream, &Mutex<Shared>)) {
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
}

/// Opens the ways that are wanted, and tells where each of them is.
fn start(port: u16, code: &str, ways: Ways, shared: &Arc<Mutex<Shared>>) {
    let Some(own) = own_address(Ipv4Addr::new(192, 168, 255, 255).into()) else {
        return say(&Answer::Failed { reason: "no network".into() });
    };
    let open = |port: u16, serve: fn(TcpStream, &Mutex<Shared>)| match listen(port) {
        Ok((listener, port)) => {
            welcome(listener, shared, serve);
            Some(port)
        }
        Err(reason) => {
            say(&Answer::Failed { reason });
            None
        }
    };
    let opened = |way: &str, port: u16| {
        say(&Answer::Opened { way: way.into(), address: own.to_string(), port });
    };
    if ways.kodi || ways.vlc {
        if let Some(port) = open(KODI_AND_VLC, serve_kodi_and_vlc) {
            for way in [ways.kodi.then_some("kodi"), ways.vlc.then_some("vlc")].into_iter().flatten() {
                opened(way, port);
            }
        }
    }
    if let Some(port) = ways.mpd.then(|| open(MPD, serve_mpd)).flatten() {
        opened("mpd", port);
    }
    if let Some(port) = ways.mpc.then(|| open(MPC, serve_mpc)).flatten() {
        opened("mpc", port);
    }
    #[cfg(not(windows))]
    if let Some(port) = ways.page.then(|| open(port, serve_page)).flatten() {
        say(&own_page::place(own, port, code));
    }
    #[cfg(windows)]
    let _ = (port, code);
}

fn main() {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut listens = false;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        // (What it does not know is left out.)
        match talk::unpack::<Order>(&line) {
            Some(Order::Start { port, code, ways }) if !listens => {
                {
                    let mut shared = lock(&shared);
                    shared.code.clone_from(&code);
                    shared.ways = Some(ways);
                }
                start(port, &code, ways, &shared);
                listens = true;
            }
            Some(Order::State(state)) => lock(&shared).renew(state),
            // Its end is also the end of everything that it gives out: ExoMotion starts it anew for another code.
            Some(Order::Stop) => return,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
        let mut all: BTreeMap<String, String> = BTreeMap::from([("host".into(), "10.0.0.2:8080".into())]);
        all.extend(headers.iter().map(|(name, value)| (name.to_string(), value.to_string())));
        Request {
            method: method.into(),
            path: path.into(),
            headers: all,
            body: body.into(),
            ..Request::default()
        }
    }

    #[test]
    fn passwords() {
        assert_eq!(password("Basic a29kaToxMjM0NTY=").as_deref(), Some("123456"));
        assert_eq!(password("basic OsWReiAxMg==").as_deref(), Some("őz 12"));
        for none in ["", "Basic", "Basic a29kaTo=", "Basic a29kaQ==", "Basic *", "Bearer a29kaToxMjM0NTY="] {
            assert_eq!(password(none), None, "{none}");
        }
    }

    #[test]
    fn apps_need_the_code() {
        let near: IpAddr = "10.0.0.9".parse().unwrap();
        let mut shared = Shared { code: "123456".into(), state: film::example(), ..Shared::default() };
        let mut ask = |request: &Request, from: IpAddr| {
            let (status, _, body) = kodi_or_vlc(request, from, &mut shared);
            (status[..3].to_string(), body)
        };
        let good = ("authorization", "Basic a29kaToxMjM0NTY=");
        let ping = r#"{"jsonrpc":"2.0","id":1,"method":"JSONRPC.Ping"}"#;
        assert_eq!(ask(&request("POST", "/jsonrpc", &[], ping), near).0, "401");
        assert!(ask(&request("POST", "/jsonrpc", &[good], ping), near).1.contains("pong"));
        assert!(ask(&request("GET", "/requests/status.xml", &[good], ""), near).1.contains("playing"));
        assert_eq!(ask(&request("GET", "/requests/../x.xml", &[good], ""), near).0, "404");
        assert_eq!(ask(&request("POST", "/jsonrpc", &[good], ping), "8.8.8.8".parse().unwrap()).0, "403");
        for page in
            [("origin", "https://evil.example"), ("sec-fetch-site", "cross-site"), ("host", "evil.example")]
        {
            assert_eq!(ask(&request("GET", "/requests/status.xml", &[good, page], ""), near).0, "403");
        }
        for host in ["my-pc", "my-pc.local:8080", "[fe80::1]:8080"] {
            assert_eq!(ask(&request("GET", "/", &[good, ("host", host)], ""), near).0, "200", "{host}");
        }
        for _ in 0..WRONG {
            assert_eq!(ask(&request("GET", "/", &[("authorization", "Basic OjE=")], ""), near).0, "401");
        }
        assert_eq!(ask(&request("GET", "/", &[good], ""), near).0, "429");
    }

    #[test]
    fn only_the_ways_that_are_wanted() {
        let near: IpAddr = "10.0.0.9".parse().unwrap();
        let ways = Ways { kodi: false, ..Ways::default() };
        let mut shared = Shared { ways: Some(ways), ..Shared::default() };
        assert_eq!(
            kodi_or_vlc(&request("POST", "/jsonrpc", &[], "{}"), near, &mut shared).0,
            "404 Not Found"
        );
        assert_eq!(
            kodi_or_vlc(&request("GET", "/requests/status.json", &[], ""), near, &mut shared).0,
            "200 OK"
        );
    }

    #[test]
    fn the_daemon_needs_the_code() {
        let near: IpAddr = "10.0.0.9".parse().unwrap();
        let mut shared = Shared { code: "12".into(), state: film::example(), ..Shared::default() };
        let mut allowed = false;
        let mut ask =
            |line: &str| for_mpd(line, near, &mut allowed, &mut shared).map_err(|(_, (number, _))| number);
        assert_eq!((ask("ping"), ask("status"), ask("password 1")), (Ok(String::new()), Err(4), Err(3)));
        assert_eq!(ask("password \"12\""), Ok(String::new()));
        assert!(ask("status").unwrap().contains("state: play") && ask("x") == Err(5));
    }
}
