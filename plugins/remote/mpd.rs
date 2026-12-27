//! The apps for the Music Player Daemon (M.A.L.P., MaximumMPD and others): lines of text, port 6600.
//! <https://mpd.readthedocs.io/en/stable/protocol.html>. Its library is empty here; the queue is the list of ExoMotion.
use crate::film::{foresee, idle, louder, place, volume};
use crate::talk_remote::{Choice, Pressed, State};
use std::time::Instant;

pub const GREETING: &str = "OK MPD 0.21.11\n";

/// Counts what has changed, so that an app that waits for news ("idle") learns of it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct News {
    pub list: u32,
    pub player: u32,
    pub mixer: u32,
}

impl News {
    /// `since`: how long ago the old state came.
    pub fn count(&mut self, old: &State, new: &State, since: Option<Instant>) {
        let ids = |state: &State| -> Vec<(String, String)> {
            state.list.iter().map(|one| (one.id.clone(), one.name.clone())).collect()
        };
        if ids(old) != ids(new) {
            self.list += 1;
        }
        let gone = since.map_or(0.0, |since| since.elapsed().as_secs_f64());
        let wanted = old.position + if old.playing { gone * old.speed.max(0.0) } else { 0.0 };
        let same = (&old.title, old.playing, place(&old.list), old.duration)
            == (&new.title, new.playing, place(&new.list), new.duration);
        if !same || (new.position - wanted).abs() > 2.0 {
            self.player += 1;
        }
        if (old.volume, old.muted) != (new.volume, new.muted) {
            self.mixer += 1;
        }
    }

    /// What is new since then, of what the app wants to know. Empty `wanted`: everything.
    pub fn since(&self, then: &News, wanted: &[String]) -> Vec<&'static str> {
        let all = [
            ("playlist", self.list != then.list),
            ("player", self.player != then.player),
            ("mixer", self.mixer != then.mixer),
        ];
        let wants = |name: &str| wanted.is_empty() || wanted.iter().any(|one| one == name);
        all.into_iter().filter(|(name, new)| *new && wants(name)).map(|(name, _)| name).collect()
    }
}

/// `play "a \"b\""` → play, a "b". Nothing: a quotation mark is missing.
pub fn words(line: &str) -> Option<Vec<String>> {
    let (mut all, mut letters) = (Vec::new(), line.trim().chars().peekable());
    while let Some(first) = letters.next() {
        let mut word = String::new();
        if first == '"' {
            loop {
                match letters.next()? {
                    '"' => break,
                    '\\' => word.push(letters.next()?),
                    letter => word.push(letter),
                }
            }
        } else {
            word.push(first);
            while let Some(letter) = letters.next_if(|letter| !letter.is_whitespace()) {
                word.push(letter);
            }
        }
        all.push(word);
        while letters.next_if(|letter| letter.is_whitespace()).is_some() {}
    }
    Some(all)
}

/// The number of the error and its text.
pub type Problem = (u32, String);

const COMMANDS: [&str; 57] = [
    "add",
    "albumart",
    "binarylimit",
    "close",
    "commands",
    "consume",
    "count",
    "crossfade",
    "currentsong",
    "decoders",
    "find",
    "getvol",
    "idle",
    "list",
    "listall",
    "listallinfo",
    "listfiles",
    "listpartitions",
    "listplaylist",
    "listplaylistinfo",
    "listplaylists",
    "lsinfo",
    "mixrampdb",
    "mixrampdelay",
    "next",
    "noidle",
    "notcommands",
    "outputs",
    "password",
    "pause",
    "ping",
    "play",
    "playid",
    "playlist",
    "playlistfind",
    "playlistid",
    "playlistinfo",
    "playlistsearch",
    "plchanges",
    "plchangesposid",
    "previous",
    "random",
    "readpicture",
    "repeat",
    "replay_gain_mode",
    "replay_gain_status",
    "search",
    "seek",
    "seekcur",
    "seekid",
    "setvol",
    "single",
    "stats",
    "status",
    "stop",
    "tagtypes",
    "urlhandlers",
];

/// One command (without those about the connection itself: password, idle, close and lists of commands).
pub fn answer(
    words: &[String],
    state: &mut State,
    news: &News,
    pressed: &mut Vec<Pressed>,
) -> Result<String, Problem> {
    let Some((command, rest)) = words.split_first() else { return Err((5, "No command given".into())) };
    let text = |at: usize| rest.get(at).map(String::as_str);
    let number = |at: usize| -> Result<f64, Problem> {
        let word = text(at).ok_or((2, "too few arguments".to_string()))?;
        let number = word.parse::<f64>().ok().filter(|number| number.is_finite());
        number.ok_or_else(|| (2, format!("Number expected: {word}")))
    };
    let mut press = |state: &mut State, what: Pressed| {
        foresee(state, &what);
        pressed.push(what);
        Ok(String::new())
    };
    let nothing = || Ok(String::new());
    match command.as_str() {
        "status" => Ok(status(state, news)),
        "currentsong" => Ok(place(&state.list).map_or(String::new(), |at| song(state, at))),
        "stats" => {
            Ok("uptime: 1\nplaytime: 0\nartists: 0\nalbums: 0\nsongs: 0\ndb_playtime: 0\ndb_update: 0\n"
                .into())
        }
        "playlistinfo" | "plchanges" => {
            // (Of the changes everything is told: that is allowed.)
            let range = if command == "plchanges" { text(1) } else { text(0) };
            Ok(range_of(range, state.list.len())?.map(|at| song(state, at)).collect())
        }
        "plchangesposid" => {
            let line = |(at, one): (usize, &Choice)| format!("cpos: {at}\nId: {}\n", id(one, at));
            Ok(state.list.iter().enumerate().map(line).collect())
        }
        "playlistid" => match text(0) {
            None => Ok((0..state.list.len()).map(|at| song(state, at)).collect()),
            Some(_) => Ok(song(state, by_id(state, number(0)?)?)),
        },
        "playlist" => {
            let line = |(at, one): (usize, &Choice)| format!("{at}:file: {}\n", line(&one.name));
            Ok(state.list.iter().enumerate().map(line).collect())
        }
        "play" | "playid" => match text(0) {
            None | Some("-1") => press(state, Pressed::Resume),
            Some(_) => {
                let at =
                    if command == "play" { by_place(state, number(0)?)? } else { by_id(state, number(0)?)? };
                // The one that is there already only goes on.
                if state.list[at].chosen && !idle(state) {
                    return press(state, Pressed::Resume);
                }
                let id = state.list[at].id.clone();
                press(state, Pressed::Play { id })
            }
        },
        "pause" => press(
            state,
            match text(0) {
                None => Pressed::Toggle,
                Some("1") => Pressed::Pause,
                Some("0") => Pressed::Resume,
                Some(other) => return Err((2, format!("Boolean (0/1) expected: {other}"))),
            },
        ),
        "stop" => press(state, Pressed::Stop),
        "next" => press(state, Pressed::Next),
        "previous" => press(state, Pressed::Previous),
        "seekcur" => {
            let value = number(0)?;
            let from_here = text(0).is_some_and(|text| text.starts_with(['+', '-']));
            press(state, if from_here { Pressed::Jump { value } } else { Pressed::GoTo { value } })
        }
        "seek" | "seekid" => {
            let at = if command == "seek" { by_place(state, number(0)?)? } else { by_id(state, number(0)?)? };
            let value = number(1)?.max(0.0);
            if !state.list[at].chosen {
                let id = state.list[at].id.clone();
                press(state, Pressed::Play { id })?;
            }
            press(state, Pressed::GoTo { value })
        }
        "setvol" => {
            let value = number(0)?;
            if !(0.0..=100.0).contains(&value) {
                return Err((2, format!("Number too large: {value}")));
            }
            press(state, Pressed::Volume { value })
        }
        "volume" => {
            let what = louder(state, number(0)?);
            press(state, what)
        }
        "getvol" => Ok(format!("volume: {}\n", volume(state))),
        "outputs" => Ok("outputid: 0\noutputname: ExoMotion\nplugin: exomotion\noutputenabled: 1\n".into()),
        "commands" => Ok(COMMANDS.iter().map(|name| format!("command: {name}\n")).collect()),
        "tagtypes" if rest.is_empty() => Ok("tagtype: Title\n".into()),
        "replay_gain_status" => Ok("replay_gain_mode: off\n".into()),
        "count" => Ok("songs: 0\nplaytime: 0\n".into()),
        "listpartitions" => Ok("partition: default\n".into()),
        "albumart" => Err((50, "No file exists".into())),
        // What is not there is empty, and what cannot be changed here stays as it is.
        "ping" | "notcommands" | "tagtypes" | "urlhandlers" | "decoders" | "lsinfo" | "listplaylists"
        | "listplaylist" | "listplaylistinfo" | "list" | "find" | "search" | "listall" | "listallinfo"
        | "listfiles" | "playlistfind" | "playlistsearch" | "readpicture" | "binarylimit" | "repeat"
        | "random" | "single" | "consume" | "crossfade" | "mixrampdb" | "mixrampdelay"
        | "replay_gain_mode" | "noidle" => nothing(),
        "add" => Err((50, "No such directory".into())),
        other => Err((5, format!("unknown command \"{}\"", line(other)))),
    }
}

/// In one line.
fn line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

fn id(one: &Choice, at: usize) -> u64 {
    one.id.parse().unwrap_or(at as u64)
}

fn by_place(state: &State, at: f64) -> Result<usize, Problem> {
    let there = at >= 0.0 && (at as usize) < state.list.len();
    there.then_some(at as usize).ok_or((2, "Bad song index".into()))
}

fn by_id(state: &State, wanted: f64) -> Result<usize, Problem> {
    let mut all = state.list.iter().enumerate();
    let found = all.find(|(at, one)| id(one, *at) as f64 == wanted);
    found.map(|(at, _)| at).ok_or((50, "No such song".into()))
}

/// Nothing: all; "2": this one; "2:5" and "2:": from there, the end not included.
fn range_of(text: Option<&str>, count: usize) -> Result<std::ops::Range<usize>, Problem> {
    let Some(text) = text.filter(|text| *text != "-1") else { return Ok(0..count) };
    let wrong = || (2, format!("Integer or range expected: {text}"));
    let number = |text: &str| text.parse::<usize>().map_err(|_| wrong());
    let (from, to) = match text.split_once(':') {
        Some((from, "")) => (number(from)?, count),
        Some((from, to)) => (number(from)?, number(to)?),
        None if number(text)? >= count => return Err((2, "Bad song index".into())),
        None => (number(text)?, number(text)? + 1),
    };
    let to = to.min(count);
    Ok(from.min(to)..to)
}

fn song(state: &State, at: usize) -> String {
    let one = &state.list[at];
    let name = line(&one.name);
    let mut text = format!("file: {name}\n");
    if one.chosen && state.duration > 0.0 {
        text += &format!("Time: {}\nduration: {:.3}\n", state.duration.round(), state.duration);
    }
    text + &format!("Title: {name}\nPos: {at}\nId: {}\n", id(one, at))
}

fn status(state: &State, news: &News) -> String {
    let word = match (idle(state), state.playing) {
        (true, _) => "stop",
        (_, true) => "play",
        _ => "pause",
    };
    let mut text = format!(
        "volume: {}\nrepeat: 0\nrandom: 0\nsingle: 0\nconsume: 0\npartition: default\nplaylist: {}\nplaylistlength: {}\nmixrampdb: 0.000000\nstate: {word}\n",
        volume(state),
        news.list + 1,
        state.list.len()
    );
    if let Some(at) = place(&state.list) {
        text += &format!("song: {at}\nsongid: {}\n", id(&state.list[at], at));
        if !idle(state) {
            text += &format!(
                "time: {}:{}\nelapsed: {:.3}\nbitrate: 0\n",
                state.position as u64,
                state.duration.round(),
                state.position
            );
            if state.duration > 0.0 {
                text += &format!("duration: {:.3}\n", state.duration);
            }
        }
        if let Some(next) = state.list.get(at + 1) {
            text += &format!("nextsong: {}\nnextsongid: {}\n", at + 1, id(next, at + 1));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::example;

    fn ask(line: &str) -> (Result<String, u32>, Vec<Pressed>) {
        let mut pressed = Vec::new();
        let answer = answer(&words(line).unwrap(), &mut example(), &News::default(), &mut pressed);
        (answer.map_err(|(number, _)| number), pressed)
    }

    #[test]
    fn a_line() {
        assert_eq!(
            words(r#" find "(Artist == \"A b\")"  x"#).unwrap(),
            ["find", r#"(Artist == "A b")"#, "x"]
        );
        assert_eq!((words("play \"1"), words("")), (None, Some(vec![])));
    }

    #[test]
    fn what_is_told() {
        let status = ask("status").0.unwrap();
        for line in [
            "volume: 80",
            "playlistlength: 3",
            "state: play",
            "song: 1",
            "songid: 7",
            "time: 30:120",
            "elapsed: 30.500",
            "nextsongid: 9",
        ] {
            assert!(status.lines().any(|one| one == line), "{line} in {status}");
        }
        let song = "file: Őszi <film>\nTime: 120\nduration: 120.000\nTitle: Őszi <film>\nPos: 1\nId: 7\n";
        assert_eq!(
            (ask("currentsong").0.unwrap(), ask("playlistid 7").0.unwrap()),
            (song.into(), song.to_string())
        );
        let songs = |line: &str| ask(line).0.map(|text| text.matches("file: ").count());
        assert_eq!(
            (songs("playlistinfo"), songs("playlistinfo 1:"), songs("playlistinfo 0:9")),
            (Ok(3), Ok(2), Ok(3))
        );
        assert_eq!(
            (songs("playlistinfo 3"), songs("plchanges 0"), songs("playlistinfo 5:")),
            (Err(2), Ok(3), Ok(0))
        );
        assert_eq!(
            (ask("lsinfo").0, ask("kill").0, ask("add /etc/passwd").0),
            (Ok(String::new()), Err(5), Err(50))
        );
    }

    #[test]
    fn what_is_pressed() {
        for (line, wanted) in [
            ("pause", vec![Pressed::Toggle]),
            ("pause 1", vec![Pressed::Pause]),
            ("play", vec![Pressed::Resume]),
            ("play 2", vec![Pressed::Play { id: "9".into() }]),
            ("playid 4", vec![Pressed::Play { id: "4".into() }]),
            ("playid 7", vec![Pressed::Resume]),
            ("seekcur 40.5", vec![Pressed::GoTo { value: 40.5 }]),
            ("seekcur -10", vec![Pressed::Jump { value: -10.0 }]),
            ("seekcur +10", vec![Pressed::Jump { value: 10.0 }]),
            ("seekid 7 12", vec![Pressed::GoTo { value: 12.0 }]),
            ("setvol 35", vec![Pressed::Volume { value: 35.0 }]),
            ("volume -5", vec![Pressed::Volume { value: 75.0 }]),
        ] {
            assert_eq!(ask(line), (Ok(String::new()), wanted), "{line}");
        }
        for line in ["play 7", "playid 5", "setvol 101", "setvol", "pause x", "seek 0"] {
            assert!(ask(line).0.is_err() && ask(line).1.is_empty(), "{line}");
        }
    }

    #[test]
    fn news() {
        let (old, mut news) = (example(), News::default());
        let mut new = old.clone();
        news.count(&old, &new, None);
        assert_eq!(news, News::default());
        new.volume = 10.0;
        new.position = 90.0;
        news.count(&old, &new, None);
        assert_eq!(news.since(&News::default(), &[]), ["player", "mixer"]);
        assert_eq!(news.since(&News::default(), &["mixer".into(), "database".into()]), ["mixer"]);
        assert!(news.since(&news, &[]).is_empty());
    }
}
