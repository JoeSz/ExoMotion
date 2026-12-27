//! Finds the devices: Chromecasts with mDNS, televisions with SSDP. It only asks, and hears for some seconds.
use crate::dlna;
use crate::small_http::{ask, own_address, split};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Chromecast {
        place: SocketAddr,
        /// It unpacks HEVC.
        hevc: bool,
    },
    Dlna(dlna::Services),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub way: Way,
}

const CAST: &str = "_googlecast._tcp.local";
const LONG: Duration = Duration::from_secs(4);

/// A question for all services of this name.
fn question() -> Vec<u8> {
    let mut all = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in CAST.split('.') {
        all.push(part.len() as u8);
        all.extend(part.as_bytes());
    }
    // PTR; the highest bit: answer only me.
    all.extend([0, 0, 12, 0x80, 1]);
    all
}

/// A name, and where it ends. Names may point to others before them.
fn name(all: &[u8], mut at: usize) -> Option<(String, usize)> {
    let (mut parts, mut end) = (Vec::new(), None);
    for _ in 0..64 {
        let length = *all.get(at)? as usize;
        match length {
            0 => return Some((parts.join("."), end.unwrap_or(at + 1))),
            0xc0.. => {
                end = end.or(Some(at + 2));
                at = (length & 0x3f) << 8 | *all.get(at + 1)? as usize;
            }
            _ => {
                parts.push(String::from_utf8_lossy(all.get(at + 1..at + 1 + length)?).into_owned());
                at += 1 + length;
            }
        }
    }
    None
}

/// The devices in one answer.
fn chromecasts(all: &[u8], from: IpAddr) -> Option<Vec<Found>> {
    let number = |at: usize| Some(u16::from_be_bytes([*all.get(at)?, *all.get(at + 1)?]) as usize);
    let (questions, records) = (number(4)?, number(6)? + number(8)? + number(10)?);
    let mut at = 12;
    for _ in 0..questions {
        at = name(all, at)?.1 + 4;
    }
    let (mut ports, mut facts, mut places) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for _ in 0..records {
        let (of, end) = name(all, at)?;
        let (kind, length) = (number(end)?, number(end + 8)?);
        let data = end + 10;
        let bytes = all.get(data..data + length)?;
        match kind {
            1 if length == 4 => {
                let _ = places.insert(of, Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]));
            }
            33 => drop(ports.insert(of, (number(data + 4)? as u16, name(all, data + 6)?.0))),
            16 => {
                let mut texts = BTreeMap::new();
                let mut rest = bytes;
                while let Some((length, after)) = rest.split_first() {
                    let text = String::from_utf8_lossy(after.get(..*length as usize)?).into_owned();
                    if let Some((name, value)) = text.split_once('=') {
                        texts.insert(name.to_string(), value.to_string());
                    }
                    rest = &after[*length as usize..];
                }
                facts.insert(of, texts);
            }
            _ => {}
        }
        at = data + length;
    }
    let one = |(service, (port, host)): (&String, &(u16, String))| {
        let fact = |name: &str| {
            facts.get(service).and_then(|facts: &BTreeMap<String, String>| facts.get(name).cloned())
        };
        let place = places.get(host).map_or(from, |place| IpAddr::V4(*place));
        let model = fact("md").unwrap_or_default();
        let hevc = ["Ultra", "Google TV", "Chromecast HD"].iter().any(|new| model.contains(new));
        Found {
            id: format!("cast:{}", fact("id").unwrap_or_else(|| service.clone())),
            name: fact("fn").unwrap_or_else(|| service.split('.').next().unwrap_or_default().into()),
            way: Way::Chromecast { place: SocketAddr::new(place, *port), hevc },
        }
    };
    let ours = |(service, _): &(&String, &(u16, String))| service.to_lowercase().ends_with(CAST);
    Some(ports.iter().filter(ours).map(one).collect())
}

/// The value of a line "Name: value".
fn line<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case(wanted))
        .map(|(_, value)| value.trim())
}

/// Tells all devices every time when there is a new one.
pub fn search(tell: &dyn Fn(&[Found])) {
    let own = own_address(Ipv4Addr::new(239, 255, 255, 250).into()).unwrap_or(Ipv4Addr::UNSPECIFIED.into());
    let Ok(socket) = UdpSocket::bind((own, 0)) else { return };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    let wanted = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\n\
                  ST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";
    let (began, mut asked) = (Instant::now(), 0);
    let mut all: Vec<Found> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut packet = [0; 9000];
    while began.elapsed() < LONG {
        // (Twice: a packet may be lost.)
        if asked < 2 && began.elapsed() >= Duration::from_millis(900) * asked {
            asked += 1;
            let _ = socket.send_to(&question(), (Ipv4Addr::new(224, 0, 0, 251), 5353));
            let _ = socket.send_to(wanted.as_bytes(), (Ipv4Addr::new(239, 255, 255, 250), 1900));
        }
        let Ok((length, from)) = socket.recv_from(&mut packet) else { continue };
        let text = String::from_utf8_lossy(&packet[..length]);
        let new = if text.starts_with("HTTP/") {
            let Some(place) = line(&text, "location").map(String::from) else { continue };
            // (A device tells only about itself.)
            if seen.contains(&place) || split(&place).is_none_or(|(there, _)| there.ip() != from.ip()) {
                continue;
            }
            seen.push(place.clone());
            let about = ask("GET", &place, "", "").map(|(_, about)| about).unwrap_or_default();
            dlna::renderer(&about, &place).into_iter().collect()
        } else {
            chromecasts(&packet[..length], from.ip()).unwrap_or_default()
        };
        let before = all.len();
        for found in new {
            if !all.iter().any(|one| one.id == found.id) {
                all.push(found);
            }
        }
        if all.len() > before {
            all.sort_by_key(|one| one.name.to_lowercase());
            tell(&all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<u8> {
        let mut all: Vec<u8> =
            text.split('.').flat_map(|part| [&[part.len() as u8], part.as_bytes()].concat()).collect();
        all.push(0);
        all
    }

    fn record(of: &[u8], kind: u8, data: &[u8]) -> Vec<u8> {
        [of, &[0, kind, 0, 1, 0, 0, 0, 9, 0, data.len() as u8], data].concat()
    }

    #[test]
    fn an_answer_with_a_pointer() {
        let mut all = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 3];
        let service = all.len();
        let full = format!("Living-1.{CAST}");
        // PTR to the full name, which the others point to.
        let owner = words(CAST);
        let full_at = service + owner.len() + 10;
        all.extend(record(&owner, 12, &words(&full)));
        let pointer = [0xc0 | (full_at >> 8) as u8, full_at as u8];
        all.extend(record(&pointer, 33, &[&[0, 0, 0, 0, 0x1f, 0x49][..], &words("tv.local")].concat()));
        let text = |text: &str| [&[text.len() as u8], text.as_bytes()].concat();
        all.extend(record(
            &pointer,
            16,
            &[text("id=abc"), text("fn=Nappali tévé"), text("md=Chromecast Ultra")].concat(),
        ));
        all.extend(record(&words("tv.local"), 1, &[10, 0, 0, 7]));
        let found = chromecasts(&all, "10.0.0.9".parse().unwrap()).unwrap();
        let way = Way::Chromecast { place: "10.0.0.7:8009".parse().unwrap(), hevc: true };
        assert_eq!(found, [Found { id: "cast:abc".into(), name: "Nappali tévé".into(), way }]);
        // Cut off anywhere: nothing, but no crash.
        for end in 0..all.len() {
            let _ = chromecasts(&all[..end], "10.0.0.9".parse().unwrap());
        }
        // A name that points to itself.
        assert_eq!(name(&[0xc0, 0], 0), None);
    }

    #[test]
    fn lines() {
        let text = "HTTP/1.1 200 OK\r\nLOCATION: http://10.0.0.5:80/d.xml\r\n\r\n";
        assert_eq!((line(text, "location"), line(text, "st")), (Some("http://10.0.0.5:80/d.xml"), None));
        assert!(question().ends_with(&[5, b'l', b'o', b'c', b'a', b'l', 0, 0, 12, 0x80, 1]));
    }
}
