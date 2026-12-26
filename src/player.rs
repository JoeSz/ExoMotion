//! What is played and how: the state for the window, and the orders for mpv.
use crate::mpv::{Event, Mpv};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const LOUDEST: f64 = 200.0;
/// One step of the keys and of the wheel, in percent.
pub const LOUDER: f64 = 5.0;
const SPEEDS: [f64; 11] = [0.25, 0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 4.0];

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// What is open; `None`: the start page.
    pub file: Option<String>,
    pub paused: bool,
    /// The last picture is shown, there is nothing more to play.
    pub ended: bool,
    pub position: f64,
    /// 0: not known (live streams).
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    /// Why the last file could not be played (English, from mpv).
    pub error: Option<String>,
}

impl Default for State {
    fn default() -> State {
        State {
            file: None,
            paused: false,
            ended: false,
            position: 0.0,
            duration: 0.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            error: None,
        }
    }
}

impl State {
    /// Takes over what mpv tells.
    fn take(&mut self, event: Event) {
        match event {
            Event::Text(name, value) => match name.as_str() {
                "path" => {
                    if value.is_none() {
                        (self.position, self.duration, self.ended) = (0.0, 0.0, false);
                    }
                    self.file = value;
                }
                // (Properties without a value come as a text.)
                "time-pos" => self.position = 0.0,
                "duration" => self.duration = 0.0,
                "eof-reached" => self.ended = false,
                _ => {}
            },
            Event::Number(name, Some(value)) => match name.as_str() {
                "time-pos" => self.position = value,
                "duration" => self.duration = value,
                "volume" => self.volume = value,
                "speed" => self.speed = value,
                _ => {}
            },
            Event::Flag(name, Some(value)) => match name.as_str() {
                "pause" => self.paused = value,
                "mute" => self.muted = value,
                "eof-reached" => self.ended = value,
                _ => {}
            },
            Event::Started => self.error = None,
            Event::Failed(reason) => self.error = Some(reason),
            _ => {}
        }
    }
}

/// The jumps while the slider is dragged: only one at a time is on the way, the newest wish follows it.
#[derive(Default)]
struct Dragging {
    sent: Option<Instant>,
    next: Option<f64>,
}

impl Dragging {
    /// The place to jump to now, if there is any.
    fn wish(&mut self, to: f64, now: Instant) -> Option<f64> {
        // (After a second it is not waited for any more.)
        if self.sent.is_some_and(|sent| now - sent < Duration::from_secs(1)) {
            self.next = Some(to);
            return None;
        }
        self.sent = Some(now);
        self.next = None;
        Some(to)
    }

    /// mpv shows the picture of the last jump.
    fn arrived(&mut self, now: Instant) -> Option<f64> {
        self.sent = None;
        let to = self.next.take()?;
        self.wish(to, now)
    }
}

pub struct Player {
    mpv: Mpv,
    state: Mutex<State>,
    dragging: Mutex<Dragging>,
    /// What to open as soon as there is something to draw into; `None`: there is.
    waiting: Mutex<Option<Vec<String>>>,
    /// The last file, for playing again after "Stop".
    last: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

impl Player {
    /// Starts mpv and the thread that listens to it.
    pub fn start(volume: f64) -> Result<Arc<Player>, String> {
        let volume = volume.clamp(0.0, LOUDEST).to_string();
        let loudest = LOUDEST.to_string();
        let log = std::env::var("EXOMOTION_MPV_LOG").unwrap_or_default();
        let mut options = vec![
            // The own settings of the user for mpv are for his mpv.
            ("config", "no"),
            ("terminal", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            // Its own small programs for keys and texts on the picture: all of that is done by our window.
            ("load-stats-overlay", "no"),
            ("load-console", "no"),
            ("load-select", "no"),
            ("load-positioning", "no"),
            ("load-commands", "no"),
            ("load-auto-profiles", "no"),
            ("input-default-bindings", "no"),
            ("vo", "libmpv"),
            ("hwdec", "auto"),
            ("idle", "yes"),
            // At the end the last picture stays.
            ("keep-open", "yes"),
            ("volume-max", loudest.as_str()),
            ("volume", volume.as_str()),
            // Without a sound device the video is played all the same.
            ("audio-fallback-to-null", "yes"),
            ("audio-client-name", "ExoMotion"),
        ];
        if !log.is_empty() {
            options.push(("log-file", &log));
        }
        let mpv = Mpv::start(&options)?;
        mpv.observe(
            &["path"],
            &["time-pos", "duration", "volume", "speed"],
            &["pause", "mute", "eof-reached"],
        );
        let player = Arc::new(Player {
            mpv,
            state: Mutex::default(),
            dragging: Mutex::default(),
            waiting: Mutex::new(Some(Vec::new())),
            last: Mutex::default(),
        });
        let listening = player.clone();
        let listen = move || loop {
            match listening.mpv.wait() {
                Event::Over => return,
                Event::Shown => {
                    let next = lock(&listening.dragging).arrived(Instant::now());
                    if let Some(to) = next {
                        listening.jump_near(to);
                    }
                }
                event => lock(&listening.state).take(event),
            }
        };
        std::thread::Builder::new().name("mpv events".into()).spawn(listen).map_err(|err| err.to_string())?;
        Ok(player)
    }

    pub fn mpv(&self) -> &Mpv {
        &self.mpv
    }

    pub fn state(&self) -> State {
        lock(&self.state).clone()
    }

    /// The window can show pictures now: what was opened until then begins.
    pub fn can_draw(&self) {
        let files = lock(&self.waiting).take();
        if let Some(files) = files.filter(|files| !files.is_empty()) {
            self.open(&files);
        }
    }

    /// Plays the first of them. (The others will come with the playlist.)
    pub fn open(&self, files: &[String]) {
        let mut waiting = lock(&self.waiting);
        if let Some(waiting) = &mut *waiting {
            *waiting = files.to_vec();
            return;
        }
        drop(waiting);
        let Some(first) = files.first() else { return };
        *lock(&self.last) = Some(first.clone());
        self.mpv.set("pause", "no");
        self.mpv.command(&["loadfile", first]);
    }

    /// Play or pause; at the end from the beginning, after "Stop" the last file again.
    pub fn toggle(&self) {
        let state = self.state();
        if state.file.is_none() {
            let last = lock(&self.last).clone();
            if let Some(last) = last {
                self.open(&[last]);
            }
        } else if state.ended {
            self.mpv.command(&["seek", "0", "absolute"]);
            self.mpv.set("pause", "no");
        } else {
            self.mpv.set("pause", if state.paused { "no" } else { "yes" });
        }
    }

    /// The file that was opened last, also when it could not be played.
    pub fn last(&self) -> Option<String> {
        lock(&self.last).clone()
    }

    pub fn stop(&self) {
        self.mpv.command(&["stop"]);
    }

    /// Short jumps hit the second exactly; long ones go to the nearest key picture, which is faster in large files.
    pub fn jump(&self, seconds: f64) {
        let how = if seconds.abs() <= 10.0 { "relative+exact" } else { "relative+keyframes" };
        self.mpv.command(&["seek", &seconds.to_string(), how]);
    }

    fn jump_near(&self, to: f64) {
        self.mpv.command(&["seek", &to.to_string(), "absolute+keyframes"]);
    }

    /// The slider is being dragged.
    pub fn drag(&self, to: f64) {
        let now = lock(&self.dragging).wish(to, Instant::now());
        if let Some(to) = now {
            self.jump_near(to);
        }
    }

    /// The slider was let go.
    pub fn go_to(&self, to: f64) {
        *lock(&self.dragging) = Dragging::default();
        self.mpv.command(&["seek", &to.to_string(), "absolute+exact"]);
    }

    pub fn set_volume(&self, percent: f64) {
        let percent = percent.clamp(0.0, LOUDEST).round();
        // Counted on from here, also when the wheel is faster than mpv.
        lock(&self.state).volume = percent;
        self.mpv.set("volume", &percent.to_string());
        self.mpv.set("mute", "no");
    }

    pub fn change_volume(&self, by: f64) {
        self.set_volume(self.state().volume + by);
    }

    pub fn toggle_mute(&self) {
        self.mpv.command(&["cycle", "mute"]);
    }

    pub fn set_speed(&self, speed: f64) {
        lock(&self.state).speed = speed;
        self.mpv.set("speed", &speed.to_string());
    }

    pub fn change_speed(&self, faster: bool) {
        self.set_speed(next_speed(self.state().speed, faster));
    }
}

fn next_speed(now: f64, faster: bool) -> f64 {
    let next = if faster {
        SPEEDS.into_iter().find(|speed| *speed > now + 0.001)
    } else {
        SPEEDS.into_iter().rev().find(|speed| *speed < now - 0.001)
    };
    next.unwrap_or(now)
}

/// 3:07, 1:02:03
pub fn clock(seconds: f64) -> String {
    let all = if seconds.is_finite() { seconds.max(0.0) as u64 } else { 0 };
    match all / 3600 {
        0 => format!("{}:{:02}", all / 60, all % 60),
        hours => format!("{hours}:{:02}:{:02}", all / 60 % 60, all % 60),
    }
}

/// The name for the title bar: of a file its name, of an address the address.
pub fn name(file: &str) -> String {
    if file.contains("://") {
        return file.into();
    }
    Path::new(file).file_name().map_or_else(|| file.into(), |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_has_hours_only_when_needed() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(187.9), "3:07");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(-1.0), "0:00");
        assert_eq!(clock(f64::NAN), "0:00");
    }

    #[test]
    fn name_of_files_and_addresses() {
        assert_eq!(name("/a/b/Őszi film 100%.mkv"), "Őszi film 100%.mkv");
        assert_eq!(name("https://example.org/a/live.m3u8"), "https://example.org/a/live.m3u8");
    }

    #[test]
    fn speed_goes_step_by_step_and_stops_at_the_ends() {
        assert_eq!(next_speed(1.0, true), 1.1);
        assert_eq!(next_speed(1.0, false), 0.9);
        assert_eq!(next_speed(4.0, true), 4.0);
        assert_eq!(next_speed(0.25, false), 0.25);
        // Between two steps.
        assert_eq!(next_speed(1.05, false), 1.0);
    }

    #[test]
    fn only_one_jump_is_on_the_way_while_dragging() {
        let (mut dragging, start) = (Dragging::default(), Instant::now());
        assert_eq!(dragging.wish(10.0, start), Some(10.0));
        assert_eq!(dragging.wish(20.0, start), None);
        assert_eq!(dragging.wish(30.0, start), None);
        // The newest one follows, not every one.
        assert_eq!(dragging.arrived(start), Some(30.0));
        assert_eq!(dragging.arrived(start), None);
        assert_eq!(dragging.wish(40.0, start), Some(40.0));
        // mpv does not answer: it goes on all the same.
        assert_eq!(dragging.wish(50.0, start + Duration::from_secs(2)), Some(50.0));
    }

    #[test]
    fn state_follows_mpv() {
        let mut state = State::default();
        state.take(Event::Failed("unrecognized file format".into()));
        assert_eq!(state.error.as_deref(), Some("unrecognized file format"));
        state.take(Event::Started);
        state.take(Event::Text("path".into(), Some("/a.mkv".into())));
        state.take(Event::Number("time-pos".into(), Some(5.0)));
        state.take(Event::Number("duration".into(), Some(60.0)));
        state.take(Event::Flag("eof-reached".into(), Some(true)));
        assert_eq!(
            (state.error.clone(), state.position, state.duration, state.ended),
            (None, 5.0, 60.0, true)
        );
        // "Stop"
        state.take(Event::Text("path".into(), None));
        assert_eq!(state, State::default());
    }
}
