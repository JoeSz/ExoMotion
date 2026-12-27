//! The apps for Media Player Classic (Wifi Remote Play, MPC Remote): its web interface, port 13579.
//! <https://github.com/clsid2/mpc-hc/blob/develop/src/mpc-hc/WebClientSocket.cpp>. This language knows no password at all.
use crate::film::{
    clock, foresee, idle, louder, next_audio, next_subtitle, place, safe, to_percent, toggle_subtitle, value,
    volume,
};
use crate::talk_remote::{Pressed, State};

/// `form`: what came with the address and in the body.
pub fn answer(
    path: &str,
    form: &str,
    state: &mut State,
    pressed: &mut Vec<Pressed>,
) -> Option<(&'static str, String)> {
    const PAGE: &str = "text/html; charset=utf-8";
    Some(match path {
        "/command.html" => {
            if let Some(what) = order(form, state) {
                foresee(state, &what);
                pressed.push(what);
            }
            (PAGE, String::new())
        }
        "/variables.html" => (PAGE, variables(state)),
        "/status.html" => {
            let quoted = |text: &str| text.replace(['"', '\\', '\r', '\n'], " ");
            let (title, word) = (quoted(&state.title), word(state).1);
            let (at, all) = (milliseconds(state.position), milliseconds(state.duration));
            let (at_text, all_text) = (clock(state.position), clock(state.duration));
            let muted = i64::from(state.muted);
            let status = format!(
                "OnStatus(\"{title}\", \"{word}\", {at}, \"{at_text}\", {all}, \"{all_text}\", {muted}, {}, \"{title}\")",
                volume(state)
            );
            (PAGE, status)
        }
        "/info.html" => {
            let (title, at, all) = (safe(&state.title), clock(state.position), clock(state.duration));
            (PAGE, format!("<!DOCTYPE html>\n<html><body><p id=\"mpchc_np\">&laquo; MPC-HC v2.3.0 &bull; {title} &bull; {at}/{all} &bull; 0 B &raquo;</p></body></html>\n"))
        }
        // (Some apps look whether anybody is there.)
        "/" | "/index.html" | "/controls.html" => {
            (PAGE, "<!DOCTYPE html>\n<html><head><title>MPC-HC WebServer</title></head><body>ExoMotion</body></html>\n".into())
        }
        _ => return None,
    })
}

fn milliseconds(seconds: f64) -> u64 {
    (seconds.max(0.0) * 1000.0) as u64
}

fn word(state: &State) -> (i64, &'static str) {
    match (idle(state), state.playing) {
        (true, _) => (0, "Stopped"),
        (_, true) => (2, "Playing"),
        _ => (1, "Paused"),
    }
}

fn variables(state: &State) -> String {
    let title = safe(&state.title);
    let name =
        |list: &[crate::talk_remote::Choice]| place(list).map_or(String::new(), |at| safe(&list[at].name));
    let (number, word) = word(state);
    let all = [
        ("file", title.clone()),
        ("filepatharg", String::new()),
        ("filepath", title),
        ("filedirarg", String::new()),
        ("filedir", String::new()),
        ("state", number.to_string()),
        ("statestring", word.into()),
        ("position", milliseconds(state.position).to_string()),
        ("positionstring", clock(state.position)),
        ("duration", milliseconds(state.duration).to_string()),
        ("durationstring", clock(state.duration)),
        ("volumelevel", volume(state).to_string()),
        ("muted", i64::from(state.muted).to_string()),
        ("playbackrate", if state.speed > 0.0 { state.speed.to_string() } else { "1".into() }),
        ("size", "0 B".into()),
        ("reloadtime", "0".into()),
        ("version", "2.3.0.0".into()),
        ("audiotrack", name(&state.audio)),
        ("subtitletrack", name(&state.subtitles)),
    ];
    let lines: String = all.iter().map(|(id, value)| format!("<p id=\"{id}\">{value}</p>\n")).collect();
    format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>MPC-HC WebServer - Variables</title></head><body class=\"page-variables\">\n{lines}</body></html>\n")
}

/// The numbers of the menu of MPC.
fn order(form: &str, state: &State) -> Option<Pressed> {
    let jump = |value: f64| Some(Pressed::Jump { value });
    match value(form, "wm_command")?.trim().parse::<i64>().ok()? {
        -1 => match value(form, "position") {
            Some(text) => {
                let mut seconds = 0.0;
                for part in text.split(':') {
                    seconds =
                        seconds * 60.0 + part.trim().parse::<f64>().ok().filter(|part| part.is_finite())?;
                }
                Some(Pressed::GoTo { value: seconds.max(0.0) })
            }
            None => {
                let percent = value(form, "percent")?.trim().parse::<f64>().ok()?;
                percent.is_finite().then(|| to_percent(state, percent))
            }
        },
        -2 => {
            let value =
                value(form, "volume")?.trim().parse::<f64>().ok().filter(|value| value.is_finite())?;
            Some(Pressed::Volume { value: value.clamp(0.0, 100.0) })
        }
        -3 => {
            let at = value(form, "index")?.trim().parse::<usize>().ok()?;
            Some(Pressed::Play { id: state.list.get(at)?.id.clone() })
        }
        830 | 831 => Some(Pressed::FullScreen),
        887 => Some(Pressed::Resume),
        888 => Some(Pressed::Pause),
        889 => Some(Pressed::Toggle),
        890 => Some(Pressed::Stop),
        894 => Some(Pressed::Speed { value: (state.speed - 0.1).clamp(0.25, 4.0) }),
        895 => Some(Pressed::Speed { value: (state.speed + 0.1).clamp(0.25, 4.0) }),
        896 => Some(Pressed::Speed { value: 1.0 }),
        897 => jump(-2.0),
        898 => jump(2.0),
        899 => jump(-5.0),
        900 => jump(5.0),
        901 => jump(-20.0),
        902 => jump(20.0),
        903 => jump(-60.0),
        904 => jump(60.0),
        907 => Some(louder(state, 5.0)),
        908 => Some(louder(state, -5.0)),
        909 => Some(Pressed::Mute),
        919 | 921 => Some(Pressed::Previous),
        920 | 922 => Some(Pressed::Next),
        952 => next_audio(state, 1),
        953 => next_audio(state, -1),
        954 => next_subtitle(state, 1),
        955 => next_subtitle(state, -1),
        956 => toggle_subtitle(state),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::example;

    #[test]
    fn what_is_pressed() {
        let press = |form: &str| {
            let mut pressed = Vec::new();
            answer("/command.html", form, &mut example(), &mut pressed).unwrap();
            pressed
        };
        for (form, wanted) in [
            ("wm_command=889", Pressed::Toggle),
            ("wm_command=-1&position=00%3A01%3A05", Pressed::GoTo { value: 65.0 }),
            ("wm_command=-1&percent=50", Pressed::GoTo { value: 60.0 }),
            ("wm_command=-2&volume=250", Pressed::Volume { value: 100.0 }),
            ("wm_command=952", Pressed::Audio { id: "2".into() }),
            ("wm_command=900&null=0", Pressed::Jump { value: 5.0 }),
        ] {
            assert_eq!(press(form), [wanted], "{form}");
        }
        // (816 would end the program.)
        for form in ["", "wm_command=816", "wm_command=-1", "wm_command=-1&percent=NaN", "wm_command=x"] {
            assert_eq!(press(form), [], "{form}");
        }
    }

    #[test]
    fn what_is_told() {
        let get = |path: &str| answer(path, "", &mut example(), &mut Vec::new());
        let variables = get("/variables.html").unwrap().1;
        for line in [
            "<p id=\"file\">Őszi &lt;film&gt;</p>",
            "<p id=\"state\">2</p>",
            "<p id=\"position\">30500</p>",
            "<p id=\"durationstring\">00:02:00</p>",
            "<p id=\"volumelevel\">80</p>",
        ] {
            assert!(variables.contains(line), "{line} in {variables}");
        }
        assert!(get("/status.html")
            .unwrap()
            .1
            .starts_with("OnStatus(\"Őszi <film>\", \"Playing\", 30500, \"00:00:30\", 120000,"));
        assert!(get("/browser.html").is_none() && get("/snapshot.jpg").is_none());
    }
}
