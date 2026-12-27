//! As much HTTP as the plugins need that are talked to from the own network (plugins/cast, plugins/remote). One answer for each connection.
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Result, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

/// Longer ones are not from us.
const LONGEST: u64 = 64 * 1024;

#[derive(Debug, Default, PartialEq)]
pub struct Request {
    pub method: String,
    /// Without what follows the question mark.
    pub path: String,
    /// What follows it, as it came.
    pub query: String,
    /// The names in small letters.
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

impl Request {
    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }
}

pub fn read(from: impl Read) -> Option<Request> {
    let mut from = BufReader::new(from.take(LONGEST));
    let mut line = String::new();
    from.read_line(&mut line).ok()?;
    let mut words = line.split_whitespace();
    let (method, address) = (words.next()?.to_string(), words.next()?);
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let (path, query) = (path.to_string(), query.to_string());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        // (An end before the empty line: not a whole request.)
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line.trim().is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.insert(name.trim().to_lowercase(), value.trim().to_string());
    }
    let length = headers.get("content-length").map_or(Some(0), |length| length.parse::<usize>().ok())?;
    if length as u64 > LONGEST {
        return None;
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).ok()?;
    Some(Request { method, path, query, headers, body: String::from_utf8(body).ok()? })
}

/// `head`: more lines, each with its end.
pub fn begin(to: &mut impl Write, status: &str, kind: &str, head: &str) -> Result<()> {
    write!(to, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nConnection: close\r\n{head}\r\n")
}

pub fn answer(to: &mut impl Write, status: &str, kind: &str, head: &str, body: &[u8]) -> Result<()> {
    begin(to, status, kind, &format!("Content-Length: {}\r\n{head}", body.len()))?;
    to.write_all(body)?;
    to.flush()
}

/// The own address in the network of this other one. (Nothing is sent.)
pub fn own_address(other: IpAddr) -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((other, 9)).ok()?;
    Some(socket.local_addr().ok()?.ip()).filter(|own| !own.is_unspecified())
}

/// In the own network, or this computer.
#[allow(dead_code)]
pub fn is_near(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_near(IpAddr::V4(v4)),
            None => {
                v6.is_loopback()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
            }
        },
    }
}

/// "http://192.168.1.7:8080/a/b" → the address and the path.
pub fn split(url: &str) -> Option<(SocketAddr, String)> {
    let rest = url.trim().strip_prefix("http://")?;
    let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
    let place = if place.contains(':') { place.to_string() } else { format!("{place}:80") };
    Some((place.parse().ok()?, format!("/{path}")))
}

/// Asks another computer; gives the number of its answer and the text.
#[allow(dead_code)]
pub fn ask(method: &str, url: &str, head: &str, body: &str) -> std::result::Result<(u16, String), String> {
    let (place, path) = split(url).ok_or_else(|| format!("not an address: {url}"))?;
    let said = |err: std::io::Error| format!("{place}: {err}");
    let mut stream = TcpStream::connect_timeout(&place, Duration::from_secs(4)).map_err(said)?;
    stream.set_read_timeout(Some(Duration::from_secs(8))).map_err(said)?;
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: {place}\r\nConnection: close\r\nContent-Length: {}\r\n{head}\r\n{body}", body.len())
        .map_err(said)?;
    let mut all = Vec::new();
    // (Some do not close the connection: what came until then counts.)
    let mut part = [0; 4096];
    loop {
        match stream.read(&mut part) {
            Ok(0) | Err(_) => break,
            Ok(count) => all.extend_from_slice(&part[..count]),
        }
        if whole(&all) || all.len() > 1 << 20 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&all).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").ok_or_else(|| format!("{place}: no answer"))?;
    let status = head.split_whitespace().nth(1).and_then(|status| status.parse().ok()).unwrap_or(0);
    let chunked = head.to_lowercase().contains("transfer-encoding: chunked");
    Ok((status, if chunked { without_chunks(body) } else { body.to_string() }))
}

/// Everything that its length tells is there.
fn whole(all: &[u8]) -> bool {
    let text = String::from_utf8_lossy(all);
    let Some((head, _)) = text.split_once("\r\n\r\n") else { return false };
    let length = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok())?
    });
    length.is_some_and(|length| all.len() >= head.len() + 4 + length)
}

fn without_chunks(body: &str) -> String {
    let (mut text, mut rest) = (String::new(), body);
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16).unwrap_or(0);
        if size == 0 || !after.is_char_boundary(size.min(after.len())) {
            break;
        }
        text.push_str(&after[..size.min(after.len())]);
        rest = after.get(size + 2..).unwrap_or_default();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request() {
        let text =
            "POST /do?x=1 HTTP/1.1\r\nHost: 10.0.0.2:8\r\nContent-Length: 4\r\nX-A: b: c\r\n\r\n{\"a\"";
        let request = read(text.as_bytes()).unwrap();
        assert_eq!(
            (request.method.as_str(), request.path.as_str(), request.query.as_str(), request.body.as_str()),
            ("POST", "/do", "x=1", "{\"a\"")
        );
        assert_eq!(
            (request.header("host"), request.header("x-a"), request.header("none")),
            ("10.0.0.2:8", "b: c", "")
        );
        for bad in [
            "",
            "GET\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a",
            "GET / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n",
        ] {
            assert_eq!(read(bad.as_bytes()), None, "{bad}");
        }
    }

    #[test]
    fn answers_and_places() {
        let mut out = Vec::new();
        answer(&mut out, "200 OK", "text/plain", "X-A: b\r\n", b"hey").unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Content-Length: 3\r\nX-A: b\r\n\r\nhey"), "{text}");
        assert!(whole(text.as_bytes()) && !whole(&text.as_bytes()[..text.len() - 1]));
        assert_eq!(without_chunks("3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n"), "abcde");
        assert_eq!(split("http://10.0.0.2/a/b").unwrap(), ("10.0.0.2:80".parse().unwrap(), "/a/b".into()));
        assert!(split("https://10.0.0.2/").is_none());
        let near = |text: &str| is_near(text.parse().unwrap());
        assert!(near("192.168.1.9") && near("127.0.0.1") && near("fe80::1") && near("::ffff:10.1.1.1"));
        assert!(!near("8.8.8.8") && !near("2001:db8::1") && !near("::ffff:8.8.8.8"));
    }
}
