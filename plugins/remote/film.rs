//! What the languages of the apps have in common: the state of ExoMotion, and what will come of a press.
use crate::talk_remote::{Choice, Pressed, State};

/// Nothing is open.
pub fn idle(state: &State) -> bool {
    state.title.is_empty()
}

/// The place of the one that is played now.
pub fn place(list: &[Choice]) -> Option<usize> {
    list.iter().position(|one| one.chosen)
}

/// The apps know 0 to 100; ExoMotion goes up to 200.
pub fn volume(state: &State) -> i64 {
    state.volume.round().clamp(0.0, 100.0) as i64
}

/// The place in the film, from 0 to 1.
pub fn part(state: &State) -> f64 {
    if state.duration > 0.0 {
        (state.position / state.duration).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn to_percent(state: &State, percent: f64) -> Pressed {
    Pressed::GoTo { value: state.duration * percent.clamp(0.0, 100.0) / 100.0 }
}

pub fn louder(state: &State, by: f64) -> Pressed {
    Pressed::Volume { value: (state.volume + by).clamp(0.0, 100.0) }
}

/// The next or the previous sound; after the last one the first.
pub fn next_audio(state: &State, step: isize) -> Option<Pressed> {
    let count = state.audio.len() as isize;
    if count == 0 {
        return None;
    }
    let next = place(&state.audio).map_or(0, |now| (now as isize + step).rem_euclid(count));
    Some(Pressed::Audio { id: state.audio[next as usize].id.clone() })
}

/// The same for the subtitles, where "none" is one of them.
pub fn next_subtitle(state: &State, step: isize) -> Option<Pressed> {
    let count = state.subtitles.len() as isize + 1;
    let now = place(&state.subtitles).map_or(0, |now| now as isize + 1);
    let next = (now + step).rem_euclid(count);
    (count > 1).then(|| match next {
        0 => no_subtitle(),
        next => Pressed::Subtitle { id: state.subtitles[next as usize - 1].id.clone() },
    })
}

pub fn no_subtitle() -> Pressed {
    Pressed::Subtitle { id: "no".into() }
}

/// Subtitles on or off.
pub fn toggle_subtitle(state: &State) -> Option<Pressed> {
    match place(&state.subtitles) {
        Some(_) => Some(no_subtitle()),
        None => next_subtitle(state, 1),
    }
}

/// How the state will be: the app asks at once, before ExoMotion has told it.
pub fn foresee(state: &mut State, pressed: &Pressed) {
    let choose = |list: &mut Vec<Choice>, id: &str| {
        for one in list {
            one.chosen = one.id == id;
        }
    };
    let end = if state.duration > 0.0 { state.duration } else { f64::MAX };
    match pressed {
        Pressed::Toggle => state.playing = !state.playing && !idle(state),
        Pressed::Resume => state.playing = !idle(state),
        Pressed::Pause => state.playing = false,
        Pressed::Stop => {
            (state.playing, state.position, state.duration) = (false, 0.0, 0.0);
            state.title.clear();
        }
        Pressed::Mute => state.muted = !state.muted,
        Pressed::FullScreen => state.full_screen = !state.full_screen,
        Pressed::Jump { value } => state.position = (state.position + value).clamp(0.0, end),
        Pressed::GoTo { value } => state.position = value.clamp(0.0, end),
        Pressed::Volume { value } => state.volume = *value,
        Pressed::Speed { value } => state.speed = *value,
        Pressed::Audio { id } => choose(&mut state.audio, id),
        Pressed::Subtitle { id } => choose(&mut state.subtitles, id),
        // (What another file is like is only known when it is open.)
        Pressed::Play { .. } | Pressed::Next | Pressed::Previous => {}
    }
}

/// "a=1&b=%C5%91" → the value of a name. (VLC and MPC take a "+" as it is.)
pub fn value(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (key == name).then(|| crate::plain(value))
    })
}

/// For XML and HTML.
pub fn safe(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => all.push_str("&amp;"),
            '<' => all.push_str("&lt;"),
            '>' => all.push_str("&gt;"),
            '"' => all.push_str("&quot;"),
            '\'' => all.push_str("&#39;"),
            // (Not allowed in XML, not even written otherwise.)
            letter if (letter as u32) < 32 => all.push(' '),
            letter => all.push(letter),
        }
    }
    all
}

/// 3725.4 → "01:02:05".
pub fn clock(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", all / 3600, all / 60 % 60, all % 60)
}

#[cfg(test)]
pub fn example() -> State {
    let one = |id: &str, name: &str, chosen: bool| Choice { id: id.into(), name: name.into(), chosen };
    State {
        title: "Őszi <film>".into(),
        playing: true,
        position: 30.5,
        duration: 120.0,
        volume: 80.0,
        speed: 1.0,
        list: vec![one("4", "Első", false), one("7", "Őszi <film>", true), one("9", "Utolsó", false)],
        audio: vec![one("1", "Magyar", true), one("2", "Deutsch", false)],
        subtitles: vec![one("1", "Magyar", false), one("2", "English", false)],
        ..State::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_go_round() {
        let mut state = example();
        assert_eq!(next_audio(&state, 1), Some(Pressed::Audio { id: "2".into() }));
        assert_eq!(next_audio(&state, -1), Some(Pressed::Audio { id: "2".into() }));
        assert_eq!(next_subtitle(&state, 1), Some(Pressed::Subtitle { id: "1".into() }));
        assert_eq!(next_subtitle(&state, -1), Some(Pressed::Subtitle { id: "2".into() }));
        foresee(&mut state, &Pressed::Subtitle { id: "2".into() });
        assert_eq!(next_subtitle(&state, 1), Some(no_subtitle()));
        assert_eq!(toggle_subtitle(&state), Some(no_subtitle()));
        assert_eq!((next_audio(&State::default(), 1), next_subtitle(&State::default(), 1)), (None, None));
    }

    #[test]
    fn what_will_be() {
        let mut state = example();
        foresee(&mut state, &Pressed::Jump { value: 500.0 });
        assert_eq!((state.position, part(&state)), (120.0, 1.0));
        foresee(&mut state, &Pressed::Toggle);
        assert!(!state.playing);
        foresee(&mut state, &Pressed::Stop);
        foresee(&mut state, &Pressed::Resume);
        assert!(idle(&state) && !state.playing);
    }

    #[test]
    fn texts() {
        assert_eq!(value("command=seek&val=+10%25", "val").as_deref(), Some("+10%"));
        assert_eq!((value("a", "a").as_deref(), value("a=1", "b")), (Some(""), None));
        assert_eq!(safe("<a & \"b\">\n"), "&lt;a &amp; &quot;b&quot;&gt; ");
        assert_eq!(clock(3725.4), "01:02:05");
    }
}
