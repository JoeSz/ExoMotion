//! The own page for the browser of a phone, with a QR code that leads there. (Not in the program for Windows.)
use crate::small_http::{is_near, Request};
use crate::talk_remote::{Answer, Pressed};
use crate::{named_by_number, plain, qr, talk, Refused, Shared};
use std::net::{IpAddr, SocketAddr};

/// Everything that is given out. The status, the kind and the text; and what was pressed.
pub fn respond(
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
    let code = plain(request.header("x-exo-code"));
    // (A phone that does not know a code yet is no attempt.)
    match shared.check(from, Some(code.as_str()).filter(|code| !code.is_empty())) {
        Err(Refused::Waits) => return text("429 Too Many Requests", ""),
        Err(Refused::Wrong) => return text("401 Unauthorized", ""),
        Ok(()) => {}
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
pub const SAFE: &str = "Content-Security-Policy: default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n";

/// Where it is, for ExoMotion to show.
pub fn place(own: IpAddr, port: u16, code: &str) -> Answer {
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
    Answer::Listens { address, picture }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WRONG;
    use std::collections::BTreeMap;

    fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
        let mut all: BTreeMap<String, String> =
            BTreeMap::from([("host".into(), "10.0.0.2:8010".into()), ("x-exo".into(), "1".into())]);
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
