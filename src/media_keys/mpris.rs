//! https://specifications.freedesktop.org/mpris-spec/latest/
use super::{Order, Playing};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

const PLACE: &str = "/org/mpris/MediaPlayer2";
const NAME: &str = "org.mpris.MediaPlayer2.exomotion";

struct Root {
    orders: Sender<Order>,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        let _ = self.orders.send(Order::Show);
    }

    fn quit(&self) {
        let _ = self.orders.send(Order::Quit);
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &str {
        "ExoMotion"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "exomotion"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<&str> {
        vec!["file", "http", "https"]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<&str> {
        crate::integrate::MIME_TYPES.split_terminator(';').collect()
    }
}

struct Player {
    now: Playing,
    orders: Sender<Order>,
}

/// MPRIS counts in millionths of a second.
fn micros(seconds: f64) -> i64 {
    (seconds * 1e6) as i64
}

impl Player {
    fn send(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.send(Order::Next);
    }

    fn previous(&self) {
        self.send(Order::Previous);
    }

    fn pause(&self) {
        self.send(Order::Pause);
    }

    fn play_pause(&self) {
        self.send(Order::Toggle);
    }

    fn stop(&self) {
        self.send(Order::Stop);
    }

    fn play(&self) {
        self.send(Order::Play);
    }

    fn seek(&self, offset: i64) {
        self.send(Order::Jump(offset as f64 / 1e6));
    }

    fn set_position(&self, _track: ObjectPath<'_>, position: i64) {
        self.send(Order::GoTo(position as f64 / 1e6));
    }

    fn open_uri(&self, uri: String) {
        self.send(Order::Open(vec![crate::files::from_uri(&uri)]));
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        match (self.now.loaded, self.now.paused) {
            (false, _) => "Stopped",
            (true, true) => "Paused",
            (true, false) => "Playing",
        }
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let now = &self.now;
        let mut data: HashMap<String, OwnedValue> = HashMap::new();
        let mut put = |name: &str, value: Value<'_>| {
            if let Ok(value) = value.try_to_owned() {
                data.insert(name.into(), value);
            }
        };
        let track =
            if now.loaded { "/org/exomotion/now" } else { "/org/mpris/MediaPlayer2/TrackList/NoTrack" };
        put("mpris:trackid", Value::from(ObjectPath::from_static_str_unchecked(track)));
        if now.loaded {
            put("xesam:title", Value::from(now.title.as_str()));
            if !now.artist.is_empty() {
                put("xesam:artist", Value::from(vec![now.artist.as_str()]));
            }
            if !now.album.is_empty() {
                put("xesam:album", Value::from(now.album.as_str()));
            }
            if now.duration > 0.0 {
                put("mpris:length", Value::from(micros(now.duration)));
            }
        }
        data
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.now.volume
    }

    #[zbus(property)]
    fn set_volume(&self, volume: f64) {
        self.send(Order::Volume(volume));
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(self.now.position)
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.now.can_next
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.now.can_previous
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.now.duration > 0.0
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

pub struct MediaKeys {
    connection: zbus::blocking::Connection,
    shown: Playing,
}

impl MediaKeys {
    pub fn start(_window: &slint::Window, orders: Sender<Order>) -> Result<MediaKeys, String> {
        let make = || -> zbus::Result<zbus::blocking::Connection> {
            let player = Player { now: Playing::default(), orders: orders.clone() };
            let connection = zbus::blocking::connection::Builder::session()?
                .serve_at(PLACE, Root { orders })?
                .serve_at(PLACE, player)?
                .build()?;
            // A second window has a name of its own, as the specification wants it.
            if connection.request_name(NAME).is_err() {
                connection.request_name(format!("{NAME}.instance{}", std::process::id()))?;
            }
            Ok(connection)
        };
        let connection = make().map_err(|err| err.to_string())?;
        Ok(MediaKeys { connection, shown: Playing::default() })
    }

    /// Tells the desktop what is different from the last time.
    pub fn show(&mut self, now: &Playing) {
        if *now == self.shown {
            return;
        }
        let Ok(place) = self.connection.object_server().interface::<_, Player>(PLACE) else { return };
        place.get_mut().now = now.clone();
        let (old, emitter) =
            (std::mem::replace(&mut self.shown, now.clone()), place.signal_emitter().clone());
        let player = place.get();
        // (Whatever goes wrong here is no reason to disturb the film.)
        let _ = zbus::block_on(async {
            if (old.loaded, old.paused) != (now.loaded, now.paused) {
                player.playback_status_changed(&emitter).await?;
            }
            if (old.loaded, &old.title, &old.artist, &old.album, old.duration)
                != (now.loaded, &now.title, &now.artist, &now.album, now.duration)
            {
                player.metadata_changed(&emitter).await?;
                player.can_seek_changed(&emitter).await?;
            }
            if old.can_next != now.can_next {
                player.can_go_next_changed(&emitter).await?;
            }
            if old.can_previous != now.can_previous {
                player.can_go_previous_changed(&emitter).await?;
            }
            if old.volume != now.volume {
                player.volume_changed(&emitter).await?;
            }
            // The desktop counts the time itself; only a jump has to be told.
            if old.loaded && !(0.0..2.0).contains(&(now.position - old.position)) {
                Player::seeked(&emitter, micros(now.position)).await?;
            }
            zbus::Result::Ok(())
        });
    }
}
