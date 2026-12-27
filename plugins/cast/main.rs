//! Plays on a Chromecast or on a television, a program of its own: ExoMotion tells it what to do in messages (docs/plugins.md).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod chromecast;
mod device;
mod dlna;
mod media;
mod search;
mod serve;
#[path = "../../src/small_http.rs"]
mod small_http;
#[path = "../../src/talk.rs"]
mod talk;
#[path = "../../src/talk_cast.rs"]
mod talk_cast;

use device::{Device, Doing, Show};
use media::Facts;
use search::{Found, Way};
use serve::{secret, Given, Server, Source};
use std::io::{BufRead, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Duration;
use talk_cast::{Answer, Form, Order, Play};

fn say(answer: &Answer) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
}

/// Something is played on a device.
struct Session {
    device: Box<dyn Device>,
    server: Server,
    own: IpAddr,
    to: IpAddr,
    way: Way,
    play: Play,
    facts: Facts,
    form: Form,
    /// The time of the device begins here: what is made while it plays has no beginning before it.
    offset: f64,
    /// Subtitles as a text, for those that have to be in the picture.
    texts: Option<PathBuf>,
}

impl Session {
    fn new(found: &Found, play: Play) -> Result<Session, String> {
        let to = match &found.way {
            Way::Chromecast { place, .. } => place.ip(),
            Way::Dlna(services) => small_http::split(&services.transport).ok_or("no address")?.0.ip(),
        };
        let own = small_http::own_address(to).ok_or("no network")?;
        let facts = media::look(&play.ffprobe, &play.path);
        let kinds = match &found.way {
            Way::Dlna(services) => dlna::kinds(services),
            Way::Chromecast { .. } => Vec::new(),
        };
        let form = media::form(&play, &facts, &found.way, &kinds);
        let device: Box<dyn Device> = match &found.way {
            Way::Chromecast { place, .. } => Box::new(chromecast::Chromecast::connect(*place)?),
            Way::Dlna(services) => Box::new(dlna::Television::new(services.clone())),
        };
        let (server, way) = (Server::start(own)?, found.way.clone());
        let at = play.position;
        let mut session =
            Session { device, server, own, to, way, play, facts, form, offset: 0.0, texts: None };
        session.begin(at)?;
        Ok(session)
    }

    /// The text of the chosen subtitles as a file with a harmless name: the filter of ffmpeg does not take every path.
    fn write_texts(&mut self) {
        let inside = self
            .play
            .subtitle
            .filter(|number| self.facts.subtitles.get(*number).is_some_and(|coder| media::is_text(coder)));
        if self.form != Form::Converted
            || self.texts.is_some()
            || (inside.is_none() && self.play.subtitle_file.is_none())
        {
            return;
        }
        let path = std::env::temp_dir().join(format!("exomotion-cast-{}.srt", std::process::id()));
        let mut words = vec!["-nostdin".to_string(), "-y".into(), "-i".into()];
        match (&self.play.subtitle_file, inside) {
            (Some(file), _) => words.push(file.clone()),
            (None, Some(number)) => {
                words.extend([self.play.path.clone(), "-map".into(), format!("0:s:{number}")])
            }
            _ => return,
        }
        words.push(path.to_string_lossy().into_owned());
        if media::command(&self.play.ffmpeg).args(words).output().is_ok_and(|done| done.status.success()) {
            self.texts = Some(path);
        }
    }

    fn begin(&mut self, at: f64) -> Result<(), String> {
        self.write_texts();
        let whole = self.form == Form::AsItIs;
        self.offset = if whole { 0.0 } else { at };
        let secret = secret();
        let chromecast = matches!(self.way, Way::Chromecast { .. });
        let folder = std::env::temp_dir();
        let (kind, source, ending) = if whole {
            let ending =
                Path::new(&self.play.path).extension().unwrap_or_default().to_string_lossy().to_lowercase();
            (media::kind_of(&self.play.path), Source::File(self.play.path.clone().into()), ending)
        } else {
            let name = self
                .texts
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned());
            let words = media::make(&self.play, &self.facts, &self.way, self.form, at, name.as_deref());
            let ending = if chromecast { "mp4" } else { "ts" };
            (
                media::made_kind(&self.way, &self.facts),
                Source::Made(self.play.ffmpeg.clone(), words, folder.clone()),
                ending.into(),
            )
        };
        // A Chromecast shows texts by itself.
        let inside = self
            .play
            .subtitle
            .filter(|number| self.facts.subtitles.get(*number).is_some_and(|coder| media::is_text(coder)));
        let subtitles = (chromecast && self.texts.is_none()).then(|| {
            let mut words = vec![
                "-nostdin".to_string(),
                "-loglevel".into(),
                "error".into(),
                "-ss".into(),
                format!("{:.3}", self.offset),
                "-i".into(),
            ];
            match (&self.play.subtitle_file, inside) {
                (Some(file), _) => words.push(file.clone()),
                (None, Some(number)) => {
                    words.extend([self.play.path.clone(), "-map".into(), format!("0:s:{number}")])
                }
                _ => return None,
            }
            words.extend(["-f".into(), "webvtt".into(), "pipe:1".into()]);
            Some(Source::Made(self.play.ffmpeg.clone(), words, folder))
        });
        let subtitles = subtitles.flatten();
        let address = format!("http://{}/{secret}", std::net::SocketAddr::new(self.own, self.server.port));
        let show = Show {
            url: format!("{address}.{ending}"),
            kind: kind.into(),
            title: self.play.title.clone(),
            at: if whole { at } else { 0.0 },
            seconds: if whole { self.facts.seconds } else { 0.0 },
            subtitles: subtitles.is_some().then(|| format!("{address}/s.vtt")),
        };
        self.server.give(Some(Given { secret, to: self.to, kind: kind.into(), source, subtitles }));
        say(&Answer::Begins { form: self.form });
        self.device.show(&show)
    }

    fn go_to(&mut self, position: f64) -> Result<(), String> {
        let position = position.clamp(0.0, (self.facts.seconds - 1.0).max(0.0));
        if self.form == Form::AsItIs {
            self.device.go_to(position)
        } else {
            // What is made while it plays begins anew there.
            self.begin(position)
        }
    }

    /// `false`: it is over.
    fn watch(&mut self, long: Duration) -> Result<bool, String> {
        let status = self.device.status(long)?;
        let position = self.offset + status.position;
        match status.doing {
            Doing::Refused => {
                // It could not play this: then something that every device can.
                let at = if status.position > 1.0 { position } else { self.play.position };
                self.form = match self.form {
                    Form::AsItIs if self.facts.video.is_empty() || self.facts.video == "h264" => Form::Packed,
                    Form::AsItIs | Form::Packed if !self.facts.video.is_empty() => Form::Converted,
                    _ => return Err("the device cannot play this".into()),
                };
                self.begin(at)?;
            }
            Doing::Ended => {
                // (What is made ends when ffmpeg breaks off, too.)
                say(&Answer::Ended);
                return Ok(false);
            }
            Doing::Gone => {
                say(&Answer::Stopped);
                return Ok(false);
            }
            doing => say(&Answer::State {
                playing: doing != Doing::Paused,
                waits: doing == Doing::Waits,
                position,
                volume: status.volume,
                muted: status.muted,
            }),
        }
        Ok(true)
    }

    fn take(&mut self, order: Order) -> Result<(), String> {
        match order {
            Order::Pause => self.device.pause(),
            Order::GoOn => self.device.go_on(),
            Order::GoTo { position } => self.go_to(position),
            Order::Volume { value } => self.device.volume(value),
            Order::Mute { on } => self.device.mute(on),
            Order::Stop | Order::Search | Order::Play(_) => Ok(()),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.server.give(None);
        if let Some(texts) = &self.texts {
            let _ = std::fs::remove_file(texts);
        }
    }
}

fn hear() -> Receiver<Order> {
    let (send, orders) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            // (What it does not know is left out.)
            if talk::unpack::<Order>(&line).is_some_and(|order| send.send(order).is_err()) {
                break;
            }
        }
    });
    orders
}

fn main() {
    let orders = hear();
    let (send, news) = channel::<Option<Vec<Found>>>();
    let mut devices: Vec<Found> = Vec::new();
    let mut session: Option<Session> = None;
    loop {
        // While nothing is played there is nothing to do but to hear.
        if session.is_none() {
            std::thread::sleep(Duration::from_millis(50));
        }
        for found in news.try_iter() {
            match found {
                Some(found) => {
                    devices = found;
                    let one = |found: &Found| {
                        let kind = if matches!(found.way, Way::Dlna(_)) { "dlna" } else { "chromecast" };
                        talk_cast::Device {
                            id: found.id.clone(),
                            name: found.name.clone(),
                            kind: kind.into(),
                        }
                    };
                    say(&Answer::Devices { devices: devices.iter().map(one).collect() });
                }
                None => say(&Answer::Searched),
            }
        }
        // Several jumps one after the other: only the last one counts.
        let mut jump = None;
        loop {
            let done = match orders.try_recv() {
                Ok(Order::Search) => {
                    let send = send.clone();
                    std::thread::spawn(move || {
                        search::search(&|found| drop(send.send(Some(found.to_vec()))));
                        let _ = send.send(None);
                    });
                    Ok(())
                }
                Ok(Order::Play(play)) => {
                    if let Some(mut old) = session.take() {
                        let _ = old.device.stop();
                    }
                    let found = devices.iter().find(|found| found.id == play.device).cloned();
                    found
                        .ok_or("the device is not there any more".to_string())
                        .and_then(|found| Session::new(&found, play))
                        .map(|new| {
                            session = Some(new);
                        })
                }
                Ok(Order::Stop) => {
                    if let Some(mut old) = session.take() {
                        let _ = old.device.stop();
                        say(&Answer::Stopped);
                    }
                    Ok(())
                }
                Ok(Order::GoTo { position }) => {
                    jump = Some(position);
                    Ok(())
                }
                Ok(order) => match &mut session {
                    // (A television without a volume of its own does not end the film.)
                    Some(session) => session.take(order).or(Ok(())),
                    None => Ok(()),
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // ExoMotion has ended: the file is not given out any more.
                    if let Some(mut old) = session.take() {
                        let _ = old.device.stop();
                    }
                    return;
                }
            };
            if let Err(reason) = done {
                session = None;
                say(&Answer::Failed { reason });
            }
        }
        if let Some(now) = &mut session {
            let gone = match jump {
                Some(position) => now.go_to(position).err(),
                None => None,
            };
            let watched = match gone {
                Some(reason) => Err(reason),
                None => now.watch(Duration::from_millis(250)),
            };
            match watched {
                Ok(true) => {}
                Ok(false) => session = None,
                Err(reason) => {
                    session = None;
                    say(&Answer::Failed { reason });
                }
            }
        }
    }
}
