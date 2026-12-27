//! The apps for Kodi (Kore, Yatse, Official Kodi Remote, SYBU): JSON-RPC 2.0 by POST to /jsonrpc.
//! <https://kodi.wiki/view/JSON-RPC_API>. Only what belongs to playing: there is no library, so every list of it is empty.
//! (Only HTTP: the other connection of Kodi, TCP 9090, knows no password. The apps manage without it.)
use crate::film::{
    foresee, idle, louder, next_audio, next_subtitle, no_subtitle, part, place, to_percent, volume,
};
use crate::talk_remote::{Choice, Pressed, State};
use serde_json::{json, Map, Value};

/// The numbers that Kodi has for its player and its list of videos.
const VIDEO: i64 = 1;
/// Seconds of a small and a large step.
const SMALL: f64 = 10.0;
const LARGE: f64 = 60.0;

/// The answer; nothing for a message that wants none, or that is none.
pub fn answer(body: &str, state: &mut State, pressed: &mut Vec<Pressed>) -> Option<String> {
    let wrong = |code: i64, text: &str| json!({ "jsonrpc": "2.0", "id": null, "error": { "code": code, "message": text } });
    let answer = match serde_json::from_str::<Value>(body) {
        Err(_) => wrong(-32700, "Parse error."),
        Ok(Value::Array(all)) if all.len() <= 50 => {
            let all: Vec<Value> = all.iter().filter_map(|one| single(one, state, pressed)).collect();
            if all.is_empty() {
                return None;
            }
            Value::Array(all)
        }
        Ok(one @ Value::Object(_)) => single(&one, state, pressed)?,
        Ok(_) => wrong(-32600, "Invalid request."),
    };
    Some(answer.to_string())
}

fn single(request: &Value, state: &mut State, pressed: &mut Vec<Pressed>) -> Option<Value> {
    let none = Value::Null;
    let method = request["method"].as_str().unwrap_or_default();
    let what = call(method, request.get("params").unwrap_or(&none), state, pressed);
    let id = request.get("id")?;
    Some(match what {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, text)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } })
        }
    })
}

type Problem = (i64, &'static str);
const UNKNOWN: Problem = (-32601, "Method not found.");
const NOT_SO: Problem = (-32602, "Invalid params.");
const CANNOT: Problem = (-32100, "Failed to execute method.");

fn call(
    method: &str,
    params: &Value,
    state: &mut State,
    pressed: &mut Vec<Pressed>,
) -> Result<Value, Problem> {
    let mut press = |state: &mut State, what: Pressed| {
        foresee(state, &what);
        pressed.push(what);
    };
    let ok = || Ok(json!("OK"));
    // What is asked for, out of everything that is known.
    let wanted = |all: Value| -> Value {
        let names = params["properties"].as_array().map(Vec::as_slice).unwrap_or_default();
        let one = |name: &Value| Some((name.as_str()?.to_string(), all.get(name.as_str()?)?.clone()));
        Value::Object(names.iter().filter_map(one).collect::<Map<String, Value>>())
    };
    match method {
        "JSONRPC.Ping" => Ok(json!("pong")),
        "JSONRPC.Version" => Ok(json!({ "version": { "major": 13, "minor": 5, "patch": 0 } })),
        "JSONRPC.Permission" => Ok(json!({ "ControlPlayback": true, "ReadData": true })),
        "Application.GetProperties" => Ok(wanted(json!({
            "name": "ExoMotion", "volume": volume(state), "muted": state.muted, "language": state.language, "sorttokens": [],
            "version": { "major": 21, "minor": 0, "revision": "ExoMotion", "tag": "stable" },
        }))),
        "Application.SetVolume" => {
            let what = match &params["volume"] {
                Value::String(way) if way == "increment" => louder(state, 5.0),
                Value::String(way) if way == "decrement" => louder(state, -5.0),
                other => Pressed::Volume { value: other.as_f64().ok_or(NOT_SO)?.clamp(0.0, 100.0) },
            };
            press(state, what);
            Ok(json!(volume(state)))
        }
        "Application.SetMute" => {
            if params["mute"].as_bool() != Some(state.muted) {
                press(state, Pressed::Mute);
            }
            Ok(json!(state.muted))
        }
        "Player.GetActivePlayers" if idle(state) => Ok(json!([])),
        "Player.GetActivePlayers" => {
            Ok(json!([{ "playerid": VIDEO, "playertype": "internal", "type": "video" }]))
        }
        "Player.GetPlayers" => {
            Ok(json!([{ "name": "ExoMotion", "playsaudio": true, "playsvideo": true, "type": "video" }]))
        }
        "Player.GetProperties" => Ok(wanted(properties(state))),
        "Player.GetItem" => Ok(json!({ "item": item(&state.title, state.duration, params) })),
        "Player.PlayPause" => {
            let what = match params["play"].as_bool() {
                Some(true) => Pressed::Resume,
                Some(false) => Pressed::Pause,
                None => Pressed::Toggle,
            };
            press(state, what);
            Ok(json!({ "speed": speed(state) }))
        }
        "Player.Stop" => {
            press(state, Pressed::Stop);
            ok()
        }
        "Player.SetSpeed" => {
            // (Kodi winds with this; here it is a step.)
            let what = match &params["speed"] {
                Value::String(way) if way == "increment" => Pressed::Jump { value: SMALL },
                Value::String(way) if way == "decrement" => Pressed::Jump { value: -SMALL },
                other => match other.as_f64().ok_or(NOT_SO)? {
                    0.0 => Pressed::Pause,
                    1.0 => Pressed::Resume,
                    fast => Pressed::Jump { value: SMALL * fast.signum() },
                },
            };
            press(state, what);
            Ok(json!({ "speed": speed(state) }))
        }
        "Player.Seek" => {
            let what = seek(&params["value"], state).ok_or(NOT_SO)?;
            press(state, what);
            Ok(
                json!({ "percentage": part(state) * 100.0, "time": time(state.position), "totaltime": time(state.duration) }),
            )
        }
        "Player.GoTo" => {
            let what = match &params["to"] {
                Value::String(way) if way == "next" => Pressed::Next,
                Value::String(way) if way == "previous" => Pressed::Previous,
                at => play(state, at)?,
            };
            press(state, what);
            ok()
        }
        "Player.Open" => {
            let what = play(state, &params["item"]["position"])?;
            press(state, what);
            ok()
        }
        "Player.SetAudioStream" => {
            let what = match &params["stream"] {
                Value::String(way) if way == "next" => next_audio(state, 1),
                Value::String(way) if way == "previous" => next_audio(state, -1),
                at => track(&state.audio, at).map(|id| Pressed::Audio { id }),
            };
            press(state, what.ok_or(NOT_SO)?);
            ok()
        }
        "Player.SetSubtitle" => {
            let what = match params["subtitle"].as_str() {
                Some("next") => next_subtitle(state, 1),
                Some("previous") => next_subtitle(state, -1),
                Some("off") => Some(no_subtitle()),
                // (The app has chosen one just before.)
                Some("on") if place(&state.subtitles).is_some() => return ok(),
                Some("on") => next_subtitle(state, 1),
                _ => track(&state.subtitles, &params["subtitle"]).map(|id| Pressed::Subtitle { id }),
            };
            press(state, what.ok_or(NOT_SO)?);
            ok()
        }
        "Playlist.GetPlaylists" => Ok(json!([{ "playlistid": VIDEO, "type": "video" }])),
        "Playlist.GetProperties" => {
            let own = params["playlistid"] == json!(VIDEO);
            Ok(wanted(json!({ "size": if own { state.list.len() } else { 0 }, "type": "video" })))
        }
        "Playlist.GetItems" => {
            let own: &[Choice] = if params["playlistid"] == json!(VIDEO) { &state.list } else { &[] };
            let from = params["limits"]["start"].as_u64().unwrap_or(0).min(own.len() as u64) as usize;
            let to = params["limits"]["end"].as_u64().unwrap_or(u64::MAX).min(own.len() as u64) as usize;
            let part = own.get(from..to).unwrap_or_default();
            let items: Vec<Value> = part.iter().map(|one| item(&one.name, 0.0, params)).collect();
            Ok(
                json!({ "items": items, "limits": { "start": from, "end": from + items.len(), "total": own.len() } }),
            )
        }
        "GUI.SetFullscreen" => {
            if params["fullscreen"].as_bool() != Some(state.full_screen) {
                press(state, Pressed::FullScreen);
            }
            Ok(json!(state.full_screen))
        }
        "GUI.GetProperties" => {
            let (id, label) = if idle(state) { (10000, "Home") } else { (12005, "Fullscreen video") };
            Ok(wanted(json!({
                "currentwindow": { "id": id, "label": label }, "currentcontrol": { "label": "" }, "fullscreen": state.full_screen,
                "skin": { "id": "exomotion", "name": "ExoMotion" }, "stereoscopicmode": { "label": "", "mode": "off" },
            })))
        }
        "XBMC.GetInfoBooleans" => Ok(each(&params["booleans"], |name| {
            json!(name == "Window.IsActive(fullscreenvideo)" && !idle(state))
        })),
        "XBMC.GetInfoLabels" => Ok(each(&params["labels"], |_| json!(""))),
        "Settings.GetSettingValue" => Ok(json!({ "value": false })),
        "Profiles.GetCurrentProfile" => Ok(json!({ "label": "ExoMotion", "lockmode": 0 })),
        "System.GetProperties" => Ok(wanted(
            json!({ "canshutdown": false, "cansuspend": false, "canhibernate": false, "canreboot": false }),
        )),
        "Input.ButtonEvent" => key(params["button"].as_str().unwrap_or_default(), state, &mut press),
        "Input.ExecuteAction" => key(params["action"].as_str().unwrap_or_default(), state, &mut press),
        _ => {
            if let Some(name) = method.strip_prefix("Input.") {
                return key(&name.to_lowercase(), state, &mut press);
            }
            // Everything that would be a list of the library: none.
            let library = [
                "VideoLibrary.Get",
                "AudioLibrary.Get",
                "Files.Get",
                "Addons.Get",
                "Favourites.Get",
                "PVR.Get",
            ];
            if library.iter().any(|begin| method.starts_with(begin)) {
                return Ok(json!({ "limits": { "start": 0, "end": 0, "total": 0 } }));
            }
            Err(UNKNOWN)
        }
    }
}

/// The buttons of the remote control, and the names of actions of Kodi.
fn key(name: &str, state: &mut State, press: &mut impl FnMut(&mut State, Pressed)) -> Result<Value, Problem> {
    let what = match name {
        "left" | "stepback" | "smallstepback" | "rewind" | "analogrewind" => {
            Some(Pressed::Jump { value: -SMALL })
        }
        "right" | "stepforward" | "fastforward" | "analogfastforward" => Some(Pressed::Jump { value: SMALL }),
        "down" | "bigstepback" | "chapterorbigstepback" => Some(Pressed::Jump { value: -LARGE }),
        "up" | "bigstepforward" | "chapterorbigstepforward" => Some(Pressed::Jump { value: LARGE }),
        "select" | "playpause" => Some(Pressed::Toggle),
        "play" => Some(Pressed::Resume),
        "pause" => Some(Pressed::Pause),
        "stop" => Some(Pressed::Stop),
        "skipnext" | "pageup" => Some(Pressed::Next),
        "skipprevious" | "pagedown" => Some(Pressed::Previous),
        "volumeup" => Some(louder(state, 5.0)),
        "volumedown" => Some(louder(state, -5.0)),
        "mute" => Some(Pressed::Mute),
        "fullscreen" | "togglefullscreen" => Some(Pressed::FullScreen),
        "back" | "previousmenu" if state.full_screen => Some(Pressed::FullScreen),
        "nextsubtitle" | "cyclesubtitle" => next_subtitle(state, 1),
        "showsubtitles" => crate::film::toggle_subtitle(state),
        "audionextlanguage" => next_audio(state, 1),
        // (The menus and lists of Kodi: there are none here, so nothing happens.)
        "back"
        | "previousmenu"
        | "home"
        | "info"
        | "osd"
        | "showosd"
        | "contextmenu"
        | "playerprocessinfo"
        | "showplayerprocessinfo"
        | "showcodec"
        | "playerdebug"
        | "playlist"
        | "queue" => None,
        _ => return Err(UNKNOWN),
    };
    if let Some(what) = what {
        press(state, what);
    }
    Ok(json!("OK"))
}

fn each(names: &Value, value: impl Fn(&str) -> Value) -> Value {
    let names = names.as_array().map(Vec::as_slice).unwrap_or_default();
    let all = names.iter().filter_map(Value::as_str).map(|name| (name.to_string(), value(name)));
    Value::Object(all.collect::<Map<String, Value>>())
}

fn speed(state: &State) -> i64 {
    i64::from(state.playing)
}

fn time(seconds: f64) -> Value {
    let all = (seconds.max(0.0) * 1000.0).round() as u64;
    let (hours, minutes) = (all / 3_600_000, all / 60_000 % 60);
    json!({ "hours": hours, "minutes": minutes, "seconds": all / 1000 % 60, "milliseconds": all % 1000 })
}

fn seek(value: &Value, state: &State) -> Option<Pressed> {
    let step = |name: &str| match name {
        "smallforward" => Some(Pressed::Jump { value: SMALL }),
        "smallbackward" => Some(Pressed::Jump { value: -SMALL }),
        "bigforward" => Some(Pressed::Jump { value: LARGE }),
        "bigbackward" => Some(Pressed::Jump { value: -LARGE }),
        _ => None,
    };
    if let Some(percent) = value.as_f64().or(value["percentage"].as_f64()) {
        return Some(to_percent(state, percent));
    }
    if let Some(name) = value.as_str().or(value["step"].as_str()) {
        return step(name);
    }
    if let Some(value) =
        value["seconds"].as_f64().filter(|_| value["minutes"].is_null() && value["hours"].is_null())
    {
        return Some(Pressed::Jump { value });
    }
    let time = value.get("time").unwrap_or(value);
    let get = |name: &str| time[name].as_f64().unwrap_or(0.0);
    ["hours", "minutes", "seconds", "milliseconds"].iter().any(|name| time[name].is_number()).then(|| {
        let value =
            get("hours") * 3600.0 + get("minutes") * 60.0 + get("seconds") + get("milliseconds") / 1000.0;
        Pressed::GoTo { value }
    })
}

/// The one at this place of the list.
fn play(state: &State, at: &Value) -> Result<Pressed, Problem> {
    let at = at.as_u64().ok_or(CANNOT)? as usize;
    Ok(Pressed::Play { id: state.list.get(at).ok_or(NOT_SO)?.id.clone() })
}

fn track(list: &[Choice], at: &Value) -> Option<String> {
    Some(list.get(at.as_u64()? as usize)?.id.clone())
}

fn properties(state: &State) -> Value {
    let sound = |at: usize, one: &Choice| {
        json!({ "index": at, "name": one.name, "language": "", "codec": "", "bitrate": 0, "channels": 0,
            "isdefault": at == 0, "isoriginal": false, "isimpaired": false, "samplerate": 0 })
    };
    let text = |at: usize, one: &Choice| json!({ "index": at, "name": one.name, "language": "", "isdefault": at == 0, "isforced": false, "isimpaired": false });
    let all = |list: &[Choice], make: &dyn Fn(usize, &Choice) -> Value| -> Vec<Value> {
        list.iter().enumerate().map(|(at, one)| make(at, one)).collect()
    };
    let now = |list: &[Choice], make: &dyn Fn(usize, &Choice) -> Value| {
        place(list).map_or(json!({}), |at| make(at, &list[at]))
    };
    json!({
        "type": "video", "speed": speed(state), "percentage": part(state) * 100.0, "time": time(state.position),
        "totaltime": time(state.duration), "playlistid": VIDEO, "position": place(&state.list).map_or(-1, |at| at as i64),
        "repeat": "off", "shuffled": false, "partymode": false, "live": false, "canseek": state.duration > 0.0,
        "canchangespeed": false, "canmove": false, "canzoom": false, "canrotate": false, "canrepeat": false, "canshuffle": false,
        "audiostreams": all(&state.audio, &sound), "currentaudiostream": now(&state.audio, &sound),
        "subtitles": all(&state.subtitles, &text), "currentsubtitle": now(&state.subtitles, &text),
        "subtitleenabled": place(&state.subtitles).is_some(), "videostreams": [], "currentvideostream": {},
    })
}

/// As Kodi tells a file that is not in its library.
fn item(name: &str, duration: f64, params: &Value) -> Value {
    let seconds = duration.max(0.0) as u64;
    let known = json!({
        "title": name, "file": name, "duration": seconds, "runtime": seconds, "art": {}, "thumbnail": "", "fanart": "",
        "artist": [], "albumartist": [], "genre": [], "director": [], "studio": [], "writer": [], "cast": [], "album": "",
        "showtitle": "", "plot": "", "description": "", "tagline": "", "displayartist": "", "season": -1, "episode": -1,
        "streamdetails": { "audio": [], "subtitle": [], "video": [] },
    });
    let mut all =
        Map::from_iter([("label".to_string(), json!(name)), ("type".to_string(), json!("unknown"))]);
    for name in params["properties"].as_array().map(Vec::as_slice).unwrap_or_default() {
        if let Some((name, value)) = name.as_str().and_then(|name| Some((name, known.get(name)?))) {
            all.insert(name.to_string(), value.clone());
        }
    }
    Value::Object(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::example;

    fn ask(state: &mut State, method: &str, params: Value) -> (Value, Vec<Pressed>) {
        let mut pressed = Vec::new();
        let body = json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params }).to_string();
        let text = answer(&body, state, &mut pressed).unwrap();
        let answer: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((&answer["id"], &answer["jsonrpc"]), (&json!(5), &json!("2.0")));
        let result = answer.get("result").unwrap_or(&answer["error"]["code"]).clone();
        (result, pressed)
    }

    #[test]
    fn how_an_app_begins() {
        let state = &mut example();
        assert_eq!(ask(state, "JSONRPC.Ping", Value::Null).0, "pong");
        let about =
            ask(state, "Application.GetProperties", json!({ "properties": ["version", "name", "what"] })).0;
        assert!(about["version"]["major"].as_i64() >= Some(12) && about.get("what").is_none(), "{about}");
        assert_eq!(ask(state, "Player.GetActivePlayers", json!({})).0[0]["playerid"], 1);
        assert_eq!(ask(&mut State::default(), "Player.GetActivePlayers", json!({})).0, json!([]));
        assert_eq!(ask(state, "VideoLibrary.GetMovies", json!({})).0["limits"]["total"], 0);
        assert_eq!(ask(state, "System.Shutdown", json!({})).0, -32601);
    }

    #[test]
    fn what_is_played() {
        let state = &mut example();
        let names = json!({ "playerid": 1, "properties": ["time", "totaltime", "speed", "position", "currentsubtitle", "currentaudiostream", "subtitles"] });
        let now = ask(state, "Player.GetProperties", names).0;
        assert_eq!(now["time"], json!({ "hours": 0, "minutes": 0, "seconds": 30, "milliseconds": 500 }));
        assert_eq!(
            (&now["totaltime"]["minutes"], &now["speed"], &now["position"]),
            (&json!(2), &json!(1), &json!(1))
        );
        assert_eq!(
            (&now["currentsubtitle"], &now["currentaudiostream"]["name"]),
            (&json!({}), &json!("Magyar"))
        );
        let item = ask(state, "Player.GetItem", json!({ "playerid": 1, "properties": ["title", "art"] })).0;
        assert_eq!(
            item["item"],
            json!({ "label": "Őszi <film>", "type": "unknown", "title": "Őszi <film>", "art": {} })
        );
        let list = ask(state, "Playlist.GetItems", json!({ "playlistid": 1 })).0;
        assert_eq!(
            (list["items"].as_array().unwrap().len(), &list["items"][2]["label"]),
            (3, &json!("Utolsó"))
        );
        assert_eq!(ask(state, "Playlist.GetItems", json!({ "playlistid": 0 })).0["items"], json!([]));
    }

    #[test]
    fn what_is_pressed() {
        let state = &mut example();
        let paused = ask(state, "Player.PlayPause", json!({ "playerid": 1, "play": "toggle" }));
        assert_eq!(paused, (json!({ "speed": 0 }), vec![Pressed::Toggle]));
        for (value, wanted) in [
            (json!({ "percentage": 50 }), Pressed::GoTo { value: 60.0 }),
            (json!(25), Pressed::GoTo { value: 30.0 }),
            (json!({ "step": "smallforward" }), Pressed::Jump { value: 10.0 }),
            (json!("bigbackward"), Pressed::Jump { value: -60.0 }),
            (json!({ "seconds": -30 }), Pressed::Jump { value: -30.0 }),
            (
                json!({ "time": { "hours": 0, "minutes": 1, "seconds": 5, "milliseconds": 500 } }),
                Pressed::GoTo { value: 65.5 },
            ),
        ] {
            assert_eq!(
                ask(state, "Player.Seek", json!({ "playerid": 1, "value": value })).1,
                [wanted],
                "{value}"
            );
        }
        assert_eq!(ask(state, "Player.Seek", json!({ "value": {} })), (json!(-32602), vec![]));
        assert_eq!(
            ask(state, "Application.SetVolume", json!({ "volume": 33 })),
            (json!(33), vec![Pressed::Volume { value: 33.0 }])
        );
        assert_eq!(
            ask(state, "Application.SetMute", json!({ "mute": "toggle" })),
            (json!(true), vec![Pressed::Mute])
        );
        assert_eq!(ask(state, "Application.SetMute", json!({ "mute": true })), (json!(true), vec![]));
        assert_eq!(
            ask(state, "Player.Open", json!({ "item": { "playlistid": 1, "position": 2 } })).1,
            [Pressed::Play { id: "9".into() }]
        );
        assert_eq!(
            ask(state, "Player.Open", json!({ "item": { "file": "/etc/passwd" } })),
            (json!(-32100), vec![])
        );
        assert_eq!(
            ask(state, "Player.SetSubtitle", json!({ "subtitle": 1 })).1,
            [Pressed::Subtitle { id: "2".into() }]
        );
        assert_eq!(ask(state, "Player.SetSubtitle", json!({ "subtitle": "on" })).1, []);
        assert_eq!(
            ask(state, "Input.ExecuteAction", json!({ "action": "stepback" })).1,
            [Pressed::Jump { value: -10.0 }]
        );
        assert_eq!(ask(state, "Input.Select", json!({})).1, [Pressed::Toggle]);
    }

    #[test]
    fn several_and_wrong_ones() {
        let (mut state, mut pressed) = (example(), Vec::new());
        let two = r#"[{"id":1,"method":"JSONRPC.Ping"},{"method":"Player.Stop"},{"id":"b","method":"no"}]"#;
        let all: Value = serde_json::from_str(&answer(two, &mut state, &mut pressed).unwrap()).unwrap();
        assert_eq!((all.as_array().unwrap().len(), &all[1]["id"], pressed.len()), (2, &json!("b"), 1));
        assert!(answer("{", &mut state, &mut pressed).unwrap().contains("-32700"));
        assert!(answer("7", &mut state, &mut pressed).unwrap().contains("-32600"));
        assert_eq!(answer(r#"{"method":"JSONRPC.Ping"}"#, &mut state, &mut pressed), None);
    }
}
