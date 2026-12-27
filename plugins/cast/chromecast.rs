//! A Chromecast: messages of JSON inside a small frame, through an encrypted connection. (The protocol "CASTV2".)
use crate::device::{Device, Doing, Show, Status};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEART: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";
/// The player that every Chromecast has.
const PLAYER: &str = "CC1AD845";
const US: &str = "sender-0";

/// The certificates of these devices are not signed by those who sign web pages: the connection is encrypted, but who is at its other
/// end is not proven. In the own network that is how all programs do it.
#[derive(Debug)]
struct AnyDevice;

impl ServerCertVerifier for AnyDevice {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        crypto().signature_verification_algorithms.supported_schemes()
    }
}

/// (It is marked as old because it knows nothing against quantum computers. Nor do these devices.)
#[allow(deprecated)]
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

#[derive(Debug, PartialEq)]
struct Message {
    from: String,
    space: String,
    text: String,
}

fn length_of(mut length: usize, all: &mut Vec<u8>) {
    while length >= 0x80 {
        all.push(length as u8 | 0x80);
        length >>= 7;
    }
    all.push(length as u8);
}

/// Protocol buffers, as far as this one message needs them: its fields 2 to 4 and 6 are texts, 1 and 5 are 0.
fn pack(to: &str, space: &str, text: &str) -> Vec<u8> {
    let mut all = vec![0x08, 0];
    for (number, value) in [(2, US), (3, to), (4, space)] {
        all.push(number << 3 | 2);
        length_of(value.len(), &mut all);
        all.extend(value.as_bytes());
    }
    all.extend([0x28, 0, 0x32]);
    length_of(text.len(), &mut all);
    all.extend(text.as_bytes());
    [&(all.len() as u32).to_be_bytes()[..], &all].concat()
}

fn number(all: &[u8], at: &mut usize) -> Option<usize> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let byte = *all.get(*at)?;
        *at += 1;
        value |= ((byte & 0x7f) as usize) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

fn unpack(all: &[u8]) -> Option<Message> {
    let mut texts: [String; 7] = Default::default();
    let mut at = 0;
    while at < all.len() {
        let tag = number(all, &mut at)?;
        match tag & 7 {
            0 => drop(number(all, &mut at)?),
            2 => {
                let length = number(all, &mut at)?;
                let value = all.get(at..at.checked_add(length)?)?;
                at += length;
                if let Some(text) = texts.get_mut(tag >> 3) {
                    *text = String::from_utf8_lossy(value).into_owned();
                }
            }
            _ => return None,
        }
    }
    let [_, _, from, _, space, _, text] = texts;
    Some(Message { from, space, text })
}

pub struct Chromecast {
    stream: StreamOwned<ClientConnection, TcpStream>,
    heard: Vec<u8>,
    asked: u64,
    beat: Instant,
    alive: Instant,
    /// The player that was started: where it hears, and its session.
    player: Option<(String, String)>,
    /// What it plays; its number.
    playing: Option<i64>,
    now: Status,
    since: Instant,
}

impl Chromecast {
    pub fn connect(place: SocketAddr) -> Result<Chromecast, String> {
        let said = |err: std::io::Error| format!("{place}: {err}");
        let stream = TcpStream::connect_timeout(&place, Duration::from_secs(5)).map_err(said)?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(said)?;
        stream.set_write_timeout(Some(Duration::from_secs(5))).map_err(said)?;
        let config = ClientConfig::builder_with_provider(Arc::new(crypto()))
            .with_safe_default_protocol_versions()
            .map_err(|err| err.to_string())?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyDevice))
            .with_no_client_auth();
        let talk = ClientConnection::new(Arc::new(config), ServerName::from(place.ip()))
            .map_err(|err| err.to_string())?;
        let mut device = Chromecast {
            stream: StreamOwned::new(talk, stream),
            heard: Vec::new(),
            asked: 0,
            beat: Instant::now(),
            alive: Instant::now(),
            player: None,
            playing: None,
            now: Status { volume: 1.0, ..Status::default() },
            since: Instant::now(),
        };
        device.say("receiver-0", CONNECTION, json!({ "type": "CONNECT" }))?;
        device.stream.sock.set_read_timeout(Some(Duration::from_millis(100))).map_err(said)?;
        device.ask("receiver-0", RECEIVER, json!({ "type": "LAUNCH", "appId": PLAYER }))?;
        let began = Instant::now();
        while device.player.is_none() {
            if began.elapsed() > Duration::from_secs(20) {
                return Err("its player does not start".into());
            }
            device.hear(Duration::from_millis(300))?;
        }
        Ok(device)
    }

    fn say(&mut self, to: &str, space: &str, what: Value) -> Result<(), String> {
        let packed = pack(to, space, &what.to_string());
        self.stream.write_all(&packed).and_then(|()| self.stream.flush()).map_err(|err| err.to_string())
    }

    fn ask(&mut self, to: &str, space: &str, mut what: Value) -> Result<(), String> {
        self.asked += 1;
        what["requestId"] = self.asked.into();
        self.say(to, space, what)
    }

    /// To what it plays.
    fn order(&mut self, mut what: Value) -> Result<(), String> {
        let (Some((player, _)), Some(playing)) = (self.player.clone(), self.playing) else { return Ok(()) };
        what["mediaSessionId"] = playing.into();
        self.ask(&player, MEDIA, what)
    }

    fn hear(&mut self, long: Duration) -> Result<(), String> {
        let began = Instant::now();
        let mut part = [0; 16 * 1024];
        while began.elapsed() < long {
            if self.beat.elapsed() > Duration::from_secs(4) {
                self.beat = Instant::now();
                self.say("receiver-0", HEART, json!({ "type": "PING" }))?;
            }
            match self.stream.read(&mut part) {
                Ok(0) => return Err("the connection has ended".into()),
                Ok(count) => self.heard.extend_from_slice(&part[..count]),
                Err(err) if [ErrorKind::WouldBlock, ErrorKind::TimedOut].contains(&err.kind()) => {}
                Err(err) => return Err(err.to_string()),
            }
            while let Some(head) = self.heard.first_chunk::<4>() {
                let length = u32::from_be_bytes(*head) as usize;
                if length > 1 << 20 {
                    return Err("no message of a Chromecast".into());
                }
                if self.heard.len() < length + 4 {
                    break;
                }
                let message = unpack(&self.heard[4..length + 4]);
                self.heard.drain(..length + 4);
                self.alive = Instant::now();
                if let Some(message) = message {
                    self.take(&message)?;
                }
            }
        }
        if self.alive.elapsed() > Duration::from_secs(20) {
            return Err("it does not answer any more".into());
        }
        Ok(())
    }

    fn take(&mut self, message: &Message) -> Result<(), String> {
        let told: Value = serde_json::from_str(&message.text).unwrap_or_default();
        match (message.space.as_str(), told["type"].as_str().unwrap_or_default()) {
            (HEART, "PING") => return self.say(&message.from, HEART, json!({ "type": "PONG" })),
            (CONNECTION, "CLOSE")
                if self.player.as_ref().is_some_and(|(player, _)| *player == message.from) =>
            {
                self.now.doing = Doing::Gone;
            }
            (RECEIVER, "LAUNCH_ERROR") => return Err("its player does not start".into()),
            (RECEIVER, "RECEIVER_STATUS") => self.take_receiver(&told["status"])?,
            (MEDIA, "MEDIA_STATUS") => self.take_media(&told["status"][0]),
            (MEDIA, "LOAD_FAILED" | "LOAD_CANCELLED" | "INVALID_REQUEST") if self.playing.is_none() => {
                self.now.doing = Doing::Refused;
            }
            _ => {}
        }
        Ok(())
    }

    fn take_receiver(&mut self, status: &Value) -> Result<(), String> {
        self.now.volume = status["volume"]["level"].as_f64().unwrap_or(self.now.volume);
        self.now.muted = status["volume"]["muted"].as_bool().unwrap_or(self.now.muted);
        let Some(applications) = status["applications"].as_array() else {
            if self.player.is_some() {
                self.now.doing = Doing::Gone;
            }
            return Ok(());
        };
        let ours = applications.iter().find(|one| one["appId"] == PLAYER);
        let place = ours.and_then(|one| {
            Some((one["transportId"].as_str()?.to_string(), one["sessionId"].as_str()?.to_string()))
        });
        match (&self.player, place) {
            (None, Some(place)) => {
                self.say(&place.0.clone(), CONNECTION, json!({ "type": "CONNECT" }))?;
                self.player = Some(place);
            }
            (Some(player), there) if there.as_ref() != Some(player) => self.now.doing = Doing::Gone,
            _ => {}
        }
        Ok(())
    }

    fn take_media(&mut self, status: &Value) {
        let Some(number) = status["mediaSessionId"].as_i64() else { return };
        let state = status["playerState"].as_str().unwrap_or_default();
        if let Some(position) = status["currentTime"].as_f64() {
            self.now.position = position;
            self.since = Instant::now();
        }
        let reason = status["idleReason"].as_str().unwrap_or_default();
        // (The end of what was played before is told, too.)
        if state == "IDLE" && self.playing.is_some_and(|playing| playing != number) {
            return;
        }
        if state != "IDLE" {
            self.playing = Some(number);
        }
        self.now.doing = match (state, reason) {
            ("PLAYING", _) => Doing::Plays,
            ("PAUSED", _) => Doing::Paused,
            ("IDLE", "FINISHED") => Doing::Ended,
            ("IDLE", "ERROR") => Doing::Refused,
            ("IDLE", "CANCELLED") => Doing::Gone,
            _ => Doing::Waits,
        };
    }
}

impl Device for Chromecast {
    fn show(&mut self, show: &Show) -> Result<(), String> {
        let (player, session) = self.player.clone().ok_or("its player is gone")?;
        let mut media = json!({
            "contentId": show.url,
            "contentType": show.kind,
            "streamType": "BUFFERED",
            "metadata": { "metadataType": 0, "title": show.title },
        });
        if show.seconds > 0.0 {
            media["duration"] = show.seconds.into();
        }
        let mut order =
            json!({ "type": "LOAD", "sessionId": session, "autoplay": true, "currentTime": show.at });
        if let Some(subtitles) = &show.subtitles {
            media["tracks"] = json!([{
                "trackId": 1, "type": "TEXT", "subtype": "SUBTITLES", "trackContentId": subtitles,
                "trackContentType": "text/vtt", "name": "Subtitles", "language": "en",
            }]);
            order["activeTrackIds"] = json!([1]);
        }
        order["media"] = media;
        self.playing = None;
        (self.now.doing, self.now.position) = (Doing::Waits, show.at);
        self.ask(&player, MEDIA, order)
    }

    fn pause(&mut self) -> Result<(), String> {
        self.order(json!({ "type": "PAUSE" }))
    }

    fn go_on(&mut self) -> Result<(), String> {
        self.order(json!({ "type": "PLAY" }))
    }

    fn go_to(&mut self, position: f64) -> Result<(), String> {
        self.now.position = position;
        self.since = Instant::now();
        self.order(json!({ "type": "SEEK", "currentTime": position }))
    }

    fn volume(&mut self, value: f64) -> Result<(), String> {
        self.ask(
            "receiver-0",
            RECEIVER,
            json!({ "type": "SET_VOLUME", "volume": { "level": value.clamp(0.0, 1.0) } }),
        )
    }

    fn mute(&mut self, on: bool) -> Result<(), String> {
        self.ask("receiver-0", RECEIVER, json!({ "type": "SET_VOLUME", "volume": { "muted": on } }))
    }

    fn stop(&mut self) -> Result<(), String> {
        let Some((_, session)) = self.player.take() else { return Ok(()) };
        self.ask("receiver-0", RECEIVER, json!({ "type": "STOP", "sessionId": session }))?;
        // (So that it arrives before the connection ends.)
        self.hear(Duration::from_millis(400))
    }

    fn status(&mut self, long: Duration) -> Result<Status, String> {
        self.hear(long)?;
        // It tells only what changes: between that the time goes on by itself.
        let since = if self.now.doing == Doing::Plays { self.since.elapsed().as_secs_f64() } else { 0.0 };
        if since > 10.0 {
            self.order(json!({ "type": "GET_STATUS" }))?;
        }
        Ok(Status { position: self.now.position + since, ..self.now })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let long = "ő".repeat(300);
        let packed = pack("receiver-0", MEDIA, &long);
        assert_eq!(u32::from_be_bytes(packed[..4].try_into().unwrap()) as usize, packed.len() - 4);
        let message = unpack(&packed[4..]).unwrap();
        assert_eq!(message, Message { from: US.into(), space: MEDIA.into(), text: long });
        for end in 0..packed.len() - 4 {
            let _ = unpack(&packed[4..4 + end]);
        }
        assert_eq!(unpack(&[0x32, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]), None);
    }
}
