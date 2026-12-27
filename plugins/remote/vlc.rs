//! The apps for VLC (VlcFreemote and others): its web interface, /requests/status.xml and the like, each also as .json.
//! <https://code.videolan.org/videolan/vlc/-/blob/3.0.x/share/lua/http/requests/README.txt>. The files of the computer are not shown.
use crate::film::{foresee, idle, next_audio, no_subtitle, part, place, safe, toggle_subtitle, value};
use crate::talk_remote::{Choice, Pressed, State};
use serde_json::{json, Map, Value};

/// VLC counts the volume so that this is 100 %.
const FULL: f64 = 256.0;
/// The first numbers in its list are the list itself.
const FIRST: u64 = 3;

/// The kind and the text; nothing: there is no such page.
pub fn answer(
    path: &str,
    query: &str,
    state: &mut State,
    pressed: &mut Vec<Pressed>,
) -> Option<(&'static str, String)> {
    let (page, form) = path.strip_prefix("/requests/")?.split_once('.')?;
    if !matches!(page, "status" | "playlist" | "browse") || !matches!(form, "xml" | "json") {
        return None;
    }
    if let Some(what) = value(query, "command").and_then(|command| order(&command, query, state)) {
        foresee(state, &what);
        pressed.push(what);
    }
    Some(match (page, form) {
        ("status", "json") => ("application/json", status(state).to_string()),
        ("status", _) => ("text/xml; charset=utf-8", status_as_xml(state)),
        ("playlist", "json") => ("application/json", list(state).to_string()),
        ("playlist", _) => ("text/xml; charset=utf-8", list_as_xml(state)),
        (_, "json") => ("application/json", json!({ "element": [] }).to_string()),
        _ => ("text/xml; charset=utf-8", format!("{HEAD}<root></root>")),
    })
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\" ?>\n";

fn order(command: &str, query: &str, state: &State) -> Option<Pressed> {
    let text = value(query, "val").unwrap_or_default();
    let number = text.trim().parse::<f64>().ok().filter(|number| number.is_finite());
    let id = value(query, "id").and_then(|id| id.parse::<u64>().ok()).and_then(|id| id.checked_sub(FIRST));
    let item = id.filter(|id| state.list.iter().any(|one| one.id == id.to_string()));
    let play = item.map(|id| Pressed::Play { id: id.to_string() });
    match command {
        "pl_play" => play.or(Some(Pressed::Resume)),
        "pl_pause" if idle(state) => play.or(Some(Pressed::Resume)),
        "pl_pause" => Some(Pressed::Toggle),
        "pl_forcepause" => Some(Pressed::Pause),
        "pl_forceresume" => Some(Pressed::Resume),
        "pl_stop" => Some(Pressed::Stop),
        "pl_next" => Some(Pressed::Next),
        "pl_previous" => Some(Pressed::Previous),
        "fullscreen" => Some(Pressed::FullScreen),
        "volume" => volume(&text, state),
        "seek" => seek(&text, state),
        "rate" => Some(Pressed::Speed { value: number.filter(|speed| *speed > 0.0)?.clamp(0.25, 4.0) }),
        "audio_track" => Some(Pressed::Audio { id: chosen(&state.audio, number? - 1.0)? }),
        "subtitle_track" if number? < 0.0 => Some(no_subtitle()),
        "subtitle_track" => Some(Pressed::Subtitle {
            id: chosen(&state.subtitles, number? - 1.0 - state.audio.len() as f64)?,
        }),
        "key" => match text.as_str() {
            "play-pause" => Some(Pressed::Toggle),
            "vol-up" => volume("+13", state),
            "vol-down" => volume("-13", state),
            "vol-mute" => Some(Pressed::Mute),
            "toggle-fullscreen" => Some(Pressed::FullScreen),
            "audio-track" => next_audio(state, 1),
            "subtitle-track" => crate::film::next_subtitle(state, 1),
            "subtitle-toggle" => toggle_subtitle(state),
            "jump+short" | "jump+extrashort" => Some(Pressed::Jump { value: 10.0 }),
            "jump-short" | "jump-extrashort" => Some(Pressed::Jump { value: -10.0 }),
            "jump+medium" | "jump+long" => Some(Pressed::Jump { value: 60.0 }),
            "jump-medium" | "jump-long" => Some(Pressed::Jump { value: -60.0 }),
            _ => None,
        },
        _ => None,
    }
}

fn chosen(list: &[Choice], at: f64) -> Option<String> {
    (at >= 0.0).then(|| list.get(at as usize)).flatten().map(|one| one.id.clone())
}

/// "+10" → 1, 10; "10" → 0, 10. (A "+" that was not written for an address arrives as a space.)
fn sign(text: &str) -> (f64, &str) {
    match text.as_bytes().first() {
        Some(b'+' | b' ') => (1.0, &text[1..]),
        Some(b'-') => (-1.0, &text[1..]),
        _ => (0.0, text),
    }
}

fn volume(text: &str, state: &State) -> Option<Pressed> {
    let (sign, rest) = sign(text);
    let percent = match rest.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok()?,
        None => rest.parse::<f64>().ok()? / FULL * 100.0,
    };
    let value = if sign == 0.0 { percent } else { state.volume + sign * percent };
    value.is_finite().then(|| Pressed::Volume { value: value.clamp(0.0, 200.0) })
}

/// "90", "+10", "-10", "50%", "1h:2m:3s", "1:02:03".
fn seek(text: &str, state: &State) -> Option<Pressed> {
    let (sign, rest) = sign(text);
    let seconds = match rest.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok()? / 100.0 * state.duration,
        None => rest.split(':').try_fold(0.0, |all, part| {
            let (part, unit) = match part.as_bytes().last()? {
                b'h' | b'H' => (&part[..part.len() - 1], 3600.0),
                b'm' | b'M' | b'\'' => (&part[..part.len() - 1], 60.0),
                b's' | b'S' | b'"' => (&part[..part.len() - 1], 1.0),
                _ => return Some(all * 60.0 + part.parse::<f64>().ok()?),
            };
            Some(all + part.parse::<f64>().ok()? * unit)
        })?,
    };
    if !seconds.is_finite() {
        return None;
    }
    Some(if sign == 0.0 {
        Pressed::GoTo { value: seconds.max(0.0) }
    } else {
        Pressed::Jump { value: sign * seconds }
    })
}

/// "Stream 0" is the picture, then the sounds, then the subtitles: these numbers come back with audio_track and subtitle_track.
fn streams(state: &State) -> Vec<(String, &'static str, &str)> {
    let sounds = state.audio.iter().map(|one| ("Audio", one.name.as_str()));
    let texts = state.subtitles.iter().map(|one| ("Subtitle", one.name.as_str()));
    let all = std::iter::once(("Video", "")).chain(sounds).chain(texts).enumerate();
    all.map(|(at, (kind, name))| (format!("Stream {at}"), kind, name)).collect()
}

fn word(state: &State) -> &'static str {
    match (idle(state), state.playing) {
        (true, _) => "stopped",
        (_, true) => "playing",
        _ => "paused",
    }
}

/// The number of an entry of the list.
fn number(one: &Choice, at: usize) -> u64 {
    one.id.parse::<u64>().unwrap_or(at as u64) + FIRST
}

fn now(state: &State) -> i64 {
    place(&state.list).map_or(-1, |at| number(&state.list[at], at) as i64)
}

/// What the two forms have in common, in the order of VLC.
fn values(state: &State) -> Vec<(&'static str, Value)> {
    let loud = if state.muted { 0 } else { (state.volume / 100.0 * FULL).round() as i64 };
    vec![
        ("fullscreen", json!(state.full_screen)),
        ("aspectratio", json!("default")),
        ("audiodelay", json!(0)),
        ("apiversion", json!(3)),
        ("currentplid", json!(now(state))),
        ("time", json!(state.position as i64)),
        ("volume", json!(loud)),
        ("length", json!(state.duration as i64)),
        ("random", json!(false)),
        ("rate", json!(if state.speed > 0.0 { state.speed } else { 1.0 })),
        ("state", json!(word(state))),
        ("loop", json!(false)),
        ("version", json!("3.0.21 (ExoMotion)")),
        ("position", json!(part(state))),
        ("repeat", json!(false)),
        ("subtitledelay", json!(0)),
        ("equalizer", json!([])),
    ]
}

fn status(state: &State) -> Value {
    let mut all: Map<String, Value> =
        values(state).into_iter().map(|(name, value)| (name.to_string(), value)).collect();
    if !idle(state) {
        let mut parts = Map::new();
        parts.insert("meta".into(), json!({ "filename": state.title, "title": state.title }));
        for (stream, kind, name) in streams(state) {
            parts.insert(stream, json!({ "Type": kind, "Language": name }));
        }
        let more = json!({ "chapter": 0, "chapters": [], "title": 0, "titles": [], "category": parts });
        all.insert("information".into(), more);
    }
    Value::Object(all)
}

fn status_as_xml(state: &State) -> String {
    let mut text = format!("{HEAD}<root>\n");
    for (name, value) in values(state) {
        let value = match value {
            Value::String(value) => value,
            Value::Array(_) => String::new(),
            value => value.to_string(),
        };
        text += &format!("<{name}>{}</{name}>\n", safe(&value));
    }
    text += "<information>\n";
    if !idle(state) {
        let title = safe(&state.title);
        text += &format!("<category name=\"meta\"><info name='filename'>{title}</info><info name='title'>{title}</info></category>\n");
        for (stream, kind, name) in streams(state) {
            text += &format!(
                "<category name='{stream}'><info name='Type'>{kind}</info><info name='Language'>{}</info></category>\n",
                safe(name)
            );
        }
    }
    text + "</information>\n<stats></stats>\n</root>\n"
}

/// The length of an entry is only known while it is played.
fn length(one: &Choice, state: &State) -> i64 {
    if one.chosen {
        state.duration as i64
    } else {
        -1
    }
}

fn list(state: &State) -> Value {
    let leaf = |(at, one): (usize, &Choice)| {
        let mut leaf = json!({ "ro": "rw", "type": "leaf", "name": one.name, "id": number(one, at).to_string(),
            "duration": length(one, state), "uri": "" });
        if one.chosen {
            leaf["current"] = json!("current");
        }
        leaf
    };
    let leaves: Vec<Value> = state.list.iter().enumerate().map(leaf).collect();
    json!({ "ro": "rw", "type": "node", "name": "", "id": "0", "children": [
        { "ro": "ro", "type": "node", "name": "Playlist", "id": "1", "children": leaves },
        { "ro": "ro", "type": "node", "name": "Media Library", "id": "2", "children": [] },
    ] })
}

fn list_as_xml(state: &State) -> String {
    let mut text =
        format!("{HEAD}<node ro=\"rw\" name=\"\" id=\"0\">\n<node ro=\"ro\" name=\"Playlist\" id=\"1\">\n");
    for (at, one) in state.list.iter().enumerate() {
        text += &format!(
            "<leaf ro=\"rw\" name=\"{}\" id=\"{}\" duration=\"{}\" uri=\"\"{}/>\n",
            safe(&one.name),
            number(one, at),
            length(one, state),
            if one.chosen { " current=\"current\"" } else { "" }
        );
    }
    text + "</node>\n<node ro=\"ro\" name=\"Media Library\" id=\"2\"></node>\n</node>\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::example;

    fn press(query: &str) -> Vec<Pressed> {
        let mut pressed = Vec::new();
        answer("/requests/status.xml", query, &mut example(), &mut pressed).unwrap();
        pressed
    }

    #[test]
    fn what_is_pressed() {
        for (query, wanted) in [
            ("command=pl_pause", Pressed::Toggle),
            ("command=pl_play&id=12", Pressed::Play { id: "9".into() }),
            ("command=pl_play&id=99", Pressed::Resume),
            ("command=seek&val=90", Pressed::GoTo { value: 90.0 }),
            ("command=seek&val=%2B10", Pressed::Jump { value: 10.0 }),
            ("command=seek&val=+10s", Pressed::Jump { value: 10.0 }),
            ("command=seek&val=-1m", Pressed::Jump { value: -60.0 }),
            ("command=seek&val=50%25", Pressed::GoTo { value: 60.0 }),
            ("command=seek&val=1h:2m:3s", Pressed::GoTo { value: 3723.0 }),
            ("command=seek&val=1:02:03", Pressed::GoTo { value: 3723.0 }),
            ("command=volume&val=128", Pressed::Volume { value: 50.0 }),
            ("command=volume&val=-128", Pressed::Volume { value: 30.0 }),
            ("command=audio_track&val=2", Pressed::Audio { id: "2".into() }),
            ("command=subtitle_track&val=3", Pressed::Subtitle { id: "1".into() }),
            ("command=subtitle_track&val=-1", Pressed::Subtitle { id: "no".into() }),
        ] {
            assert_eq!(press(query), [wanted], "{query}");
        }
        for query in [
            "",
            "command=in_play&input=file:///etc/passwd",
            "command=seek&val=",
            "command=seek&val=é",
            "command=audio_track&val=9",
        ] {
            assert_eq!(press(query), [], "{query}");
        }
    }

    #[test]
    fn what_is_told() {
        let mut state = example();
        let mut get = |path: &str| answer(path, "", &mut state, &mut Vec::new());
        let status: Value = serde_json::from_str(&get("/requests/status.json").unwrap().1).unwrap();
        assert_eq!(
            (&status["state"], &status["time"], &status["length"]),
            (&json!("playing"), &json!(30), &json!(120))
        );
        assert_eq!((&status["volume"], &status["currentplid"]), (&json!(205), &json!(10)));
        assert_eq!(status["information"]["category"]["Stream 3"]["Type"], "Subtitle");
        let xml = get("/requests/status.xml").unwrap().1;
        assert!(
            xml.contains("<state>playing</state>")
                && xml.contains("<info name='filename'>Őszi &lt;film&gt;</info>"),
            "{xml}"
        );
        let list = get("/requests/playlist.xml").unwrap().1;
        assert!(list.contains("id=\"10\" duration=\"120\" uri=\"\" current=\"current\"/>"), "{list}");
        assert!(get("/requests/browse.xml").unwrap().1.contains("<root></root>"));
        assert!(get("/requests/vlm.xml").is_none() && get("/etc/passwd").is_none());
    }
}
