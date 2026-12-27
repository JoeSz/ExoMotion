//! A television with DLNA: orders in XML over HTTP. (UPnP AVTransport and RenderingControl.)
use crate::device::{Device, Doing, Show, Status};
use crate::search::{Found, Way};
use crate::small_http::{ask, split};
use std::time::{Duration, Instant};

/// Where the television takes orders.
#[derive(Clone, Debug, PartialEq)]
pub struct Services {
    pub transport: String,
    /// Volume; not all have it.
    pub sound: Option<String>,
    pub connection: Option<String>,
}

const TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const SOUND: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
const CONNECTION: &str = "urn:schemas-upnp-org:service:ConnectionManager:1";

/// What stands in the first element of this name, whatever comes before a colon in it.
pub fn inside<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let mut at = 0;
    while let Some(open) = xml[at..].find('<').map(|open| at + open + 1) {
        let end = open + xml[open..].find('>')?;
        let tag = xml[open..end].split([' ', '\t', '\r', '\n', '/']).next().unwrap_or_default();
        if tag.rsplit(':').next() == Some(name) && !tag.is_empty() {
            if xml[..end].ends_with('/') {
                return Some("");
            }
            let close = xml[end..].find(&format!("</{tag}"))?;
            return Some(xml[end + 1..end + close].trim());
        }
        at = end;
    }
    None
}

pub fn plain(text: &str) -> String {
    let all = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")];
    all.iter().fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

fn safe(text: &str) -> String {
    let all = [("&", "&amp;"), ("<", "&lt;"), (">", "&gt;"), ("\"", "&quot;"), ("'", "&apos;")];
    all.iter().fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

/// A device from its description, which lies at this address.
pub fn renderer(about: &str, place: &str) -> Option<Found> {
    let (there, path) = split(place)?;
    let whole = |url: &str| {
        let url = plain(url);
        match split(&url) {
            // (Only on the device itself.)
            Some((other, path)) if other.ip() == there.ip() => Some(format!("http://{other}{path}")),
            Some(_) => None,
            None if url.starts_with('/') => Some(format!("http://{there}{url}")),
            None => Some(format!(
                "http://{there}{}/{url}",
                path.rsplit_once('/').map_or("", |(folder, _)| folder)
            )),
        }
    };
    let service = |kind: &str| {
        // ("…:AVTransport:1" or a later number)
        let kind = kind.trim_end_matches('1');
        let found = about
            .split("<service>")
            .skip(1)
            .find(|one| inside(one, "serviceType").is_some_and(|there| there.starts_with(kind)))?;
        whole(inside(found, "controlURL")?)
    };
    let id = inside(about, "UDN").filter(|id| !id.is_empty()).unwrap_or(place);
    Some(Found {
        id: format!("dlna:{id}"),
        name: plain(inside(about, "friendlyName").unwrap_or("DLNA")),
        way: Way::Dlna(Services {
            transport: service(TRANSPORT)?,
            sound: service(SOUND),
            connection: service(CONNECTION),
        }),
    })
}

fn order(url: &str, service: &str, action: &str, values: &str) -> Result<String, String> {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{values}</u:{action}>\
         </s:Body></s:Envelope>"
    );
    let head = format!("Content-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{service}#{action}\"\r\n");
    let (status, text) = ask("POST", url, &head, &body)?;
    if status == 200 {
        return Ok(text);
    }
    let why = inside(&text, "errorDescription").map(plain).unwrap_or_default();
    Err(format!("{action}: {status} {why}").trim().to_string())
}

fn time(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    format!("{}:{:02}:{:02}", all / 3600, all / 60 % 60, all % 60)
}

/// "0:01:02.500"; "NOT_IMPLEMENTED": nothing.
fn seconds(text: &str) -> Option<f64> {
    text.split(':').try_fold(0.0, |all, part| Some(all * 60.0 + part.parse::<f64>().ok()?))
}

/// What it says that it can play: "video/mp4", "video/x-matroska" …
pub fn kinds(services: &Services) -> Vec<String> {
    let Some(url) = &services.connection else { return Vec::new() };
    let told = order(url, CONNECTION, "GetProtocolInfo", "").unwrap_or_default();
    kinds_in(inside(&told, "Sink").unwrap_or_default())
}

fn kinds_in(sink: &str) -> Vec<String> {
    let mut all: Vec<String> = sink
        .split(',')
        .filter_map(|one| one.split(':').nth(2))
        .map(|kind| kind.trim().to_lowercase())
        .collect();
    all.sort();
    all.dedup();
    all
}

pub struct Television {
    services: Services,
    began: Instant,
    /// It has really played since the last `show`.
    played: bool,
    stopped: bool,
    now: Status,
    asked: Option<Instant>,
}

const ID: &str = "<InstanceID>0</InstanceID>";

impl Television {
    pub fn new(services: Services) -> Television {
        let mut new = Television {
            services,
            began: Instant::now(),
            played: false,
            stopped: false,
            now: Status { volume: 1.0, ..Status::default() },
            asked: None,
        };
        if let Ok(told) = new.sound("GetVolume", "") {
            new.now.volume =
                inside(&told, "CurrentVolume").and_then(|volume| volume.parse::<f64>().ok()).unwrap_or(100.0)
                    / 100.0;
        }
        if let Ok(told) = new.sound("GetMute", "") {
            new.now.muted = ["1", "true"].contains(&inside(&told, "CurrentMute").unwrap_or_default());
        }
        new
    }

    fn transport(&self, action: &str, values: &str) -> Result<String, String> {
        order(&self.services.transport, TRANSPORT, action, &format!("{ID}{values}"))
    }

    fn sound(&self, action: &str, values: &str) -> Result<String, String> {
        let url = self.services.sound.as_ref().ok_or("it does not let others change its volume")?;
        order(url, SOUND, action, &format!("{ID}<Channel>Master</Channel>{values}"))
    }
}

/// What the television is told about the file. `whole`: it can jump in it by itself.
fn about(show: &Show, whole: bool) -> String {
    // Which kind of jumping, and that it is a stream that comes as quick as it can.
    let how = if whole { "DLNA.ORG_OP=01;DLNA.ORG_CI=0" } else { "DLNA.ORG_OP=00;DLNA.ORG_CI=1" };
    let length =
        if show.seconds > 0.0 { format!(" duration=\"{}.000\"", time(show.seconds)) } else { String::new() };
    format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>{}</dc:title>\
         <upnp:class>object.item.{}Item</upnp:class><res protocolInfo=\"http-get:*:{}:{how};DLNA.ORG_FLAGS=01700000000000000000000000000000\"\
         {length}>{}</res></item></DIDL-Lite>",
        safe(&show.title),
        if show.kind.starts_with("audio/") { "audio" } else { "video" },
        show.kind,
        safe(&show.url),
    )
}

impl Device for Television {
    fn show(&mut self, show: &Show) -> Result<(), String> {
        // (Some take a new file only when they stand still.)
        let _ = self.transport("Stop", "");
        let about = safe(&about(show, show.seconds > 0.0));
        let values = format!(
            "<CurrentURI>{}</CurrentURI><CurrentURIMetaData>{about}</CurrentURIMetaData>",
            safe(&show.url)
        );
        self.transport("SetAVTransportURI", &values)?;
        self.transport("Play", "<Speed>1</Speed>")?;
        (self.began, self.played, self.stopped, self.asked) = (Instant::now(), false, false, None);
        (self.now.doing, self.now.position) = (Doing::Waits, 0.0);
        if show.at > 1.0 {
            // It can only jump once it plays.
            let began = Instant::now();
            while !self.played && began.elapsed() < Duration::from_secs(10) {
                if self.status(Duration::from_millis(400))?.doing == Doing::Refused {
                    return Ok(());
                }
            }
            self.go_to(show.at)?;
        }
        Ok(())
    }

    fn pause(&mut self) -> Result<(), String> {
        self.transport("Pause", "").map(drop)
    }

    fn go_on(&mut self) -> Result<(), String> {
        self.transport("Play", "<Speed>1</Speed>").map(drop)
    }

    fn go_to(&mut self, position: f64) -> Result<(), String> {
        self.now.position = position;
        self.transport("Seek", &format!("<Unit>REL_TIME</Unit><Target>{}</Target>", time(position))).map(drop)
    }

    fn volume(&mut self, value: f64) -> Result<(), String> {
        self.now.volume = value.clamp(0.0, 1.0);
        let percent = (self.now.volume * 100.0).round() as i32;
        self.sound("SetVolume", &format!("<DesiredVolume>{percent}</DesiredVolume>")).map(drop)
    }

    fn mute(&mut self, on: bool) -> Result<(), String> {
        self.now.muted = on;
        self.sound("SetMute", &format!("<DesiredMute>{}</DesiredMute>", i32::from(on))).map(drop)
    }

    fn stop(&mut self) -> Result<(), String> {
        self.stopped = true;
        self.transport("Stop", "").map(drop)
    }

    fn status(&mut self, long: Duration) -> Result<Status, String> {
        std::thread::sleep(long);
        if self.asked.is_some_and(|asked| asked.elapsed() < Duration::from_millis(900)) {
            return Ok(self.now);
        }
        self.asked = Some(Instant::now());
        let told = self.transport("GetTransportInfo", "")?;
        let state = inside(&told, "CurrentTransportState").unwrap_or_default().to_string();
        let failed = inside(&told, "CurrentTransportStatus") == Some("ERROR_OCCURRED");
        if let Ok(told) = self.transport("GetPositionInfo", "") {
            let position = inside(&told, "RelTime").and_then(seconds);
            self.now.position = position.unwrap_or(self.now.position);
        }
        self.played |= state == "PLAYING" && self.now.position > 0.0;
        self.now.doing = match state.as_str() {
            _ if failed && !self.played => Doing::Refused,
            "PLAYING" => Doing::Plays,
            "PAUSED_PLAYBACK" => Doing::Paused,
            "STOPPED" | "NO_MEDIA_PRESENT" if self.played => Doing::Ended,
            "STOPPED" | "NO_MEDIA_PRESENT" if self.began.elapsed() > Duration::from_secs(8) => Doing::Refused,
            _ => Doing::Waits,
        };
        Ok(self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOUT: &str = "<?xml version=\"1.0\"?><root xmlns=\"x\"><device><friendlyName>TV &amp; Co</friendlyName><UDN>uuid:1</UDN><serviceList>\
        <service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>rc/control</controlURL></service>\
        <service><serviceType>urn:schemas-upnp-org:service:AVTransport:2</serviceType><controlURL>/av</controlURL></service></serviceList></device></root>";

    #[test]
    fn a_television() {
        let found = renderer(ABOUT, "http://10.0.0.5:9197/dmr/d.xml").unwrap();
        let services = Services {
            transport: "http://10.0.0.5:9197/av".into(),
            sound: Some("http://10.0.0.5:9197/dmr/rc/control".into()),
            connection: None,
        };
        assert_eq!(
            (found.id.as_str(), found.name.as_str(), found.way),
            ("dlna:uuid:1", "TV & Co", Way::Dlna(services))
        );
        // It may not send us to somebody else.
        let bad = ABOUT.replace("<controlURL>/av", "<controlURL>http://10.0.0.6/av");
        assert!(renderer(&bad, "http://10.0.0.5:9197/d.xml").is_none());
        assert!(renderer("no xml < at all", "http://10.0.0.5/").is_none());
    }

    #[test]
    fn xml_and_times() {
        let told = "<s:Body><u:A x=\"1\"><RelTime>0:01:02</RelTime><Empty/><Other></Other></u:A></s:Body>";
        assert_eq!(
            (inside(told, "RelTime"), inside(told, "Empty"), inside(told, "None")),
            (Some("0:01:02"), Some(""), None)
        );
        assert_eq!(
            (seconds("1:01:02.5"), seconds("NOT_IMPLEMENTED"), time(3662.9).as_str()),
            (Some(3662.5), None, "1:01:02")
        );
        let sink = "http-get:*:video/mp4:DLNA.ORG_PN=X,http-get:*:video/x-matroska:*,http-get:*:video/mp4:*";
        assert_eq!(kinds_in(sink), ["video/mp4", "video/x-matroska"]);
        assert_eq!(plain(&safe("a<b> & \"c\"")), "a<b> & \"c\"");
    }
}
