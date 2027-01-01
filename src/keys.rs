//! Which key does what. Every command has its usual keys (those of VLC as far as there are any); the user can give others.
use crate::Act;
use slint::platform::Key;
use slint::SharedString;
use std::collections::BTreeMap;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Act(Act),
    /// So many seconds forward or back.
    Jump(f64),
}

pub struct Command {
    /// For the settings and the names in ui/words.slint.
    pub id: &'static str,
    usual: &'static [&'static str],
    pub wish: Wish,
}

const fn act(id: &'static str, usual: &'static [&'static str], act: Act) -> Command {
    Command { id, usual, wish: Wish::Act(act) }
}

const fn jump(id: &'static str, usual: &'static [&'static str], seconds: f64) -> Command {
    Command { id, usual, wish: Wish::Jump(seconds) }
}

/// In the order of the settings window.
pub const COMMANDS: [Command; 93] = [
    act("toggle", &["Space"], Act::Toggle),
    act("stop", &["S"], Act::Stop),
    act("next-file", &["N"], Act::NextFile),
    act("previous-file", &["P"], Act::PreviousFile),
    jump("back-3", &["Shift+Left"], -3.0),
    jump("forward-3", &["Shift+Right"], 3.0),
    jump("back-10", &["Left", "Alt+Left"], -10.0),
    jump("forward-10", &["Right", "Alt+Right"], 10.0),
    jump("back-60", &["Ctrl+Left"], -60.0),
    jump("forward-60", &["Ctrl+Right"], 60.0),
    jump("back-300", &["Ctrl+Alt+Left"], -300.0),
    jump("forward-300", &["Ctrl+Alt+Right"], 300.0),
    act("ask-time", &["Ctrl+T"], Act::AskTime),
    act("faster", &["]", "+"], Act::Faster),
    act("slower", &["[", "-"], Act::Slower),
    act("normal-speed", &["="], Act::NormalSpeed),
    act("frame-forward", &["E"], Act::FrameForward),
    act("frame-back", &["Shift+E"], Act::FrameBack),
    act("next-chapter", &["Shift+N"], Act::NextChapter),
    act("previous-chapter", &["Shift+P"], Act::PreviousChapter),
    act("part", &["X"], Act::Part),
    act("bookmark", &["Ctrl+B"], Act::Bookmark),
    act("shuffle", &["R"], Act::Shuffle),
    act("repeat", &["L"], Act::Repeat),
    act("louder", &["Up", "Ctrl+Up"], Act::Louder),
    act("quieter", &["Down", "Ctrl+Down"], Act::Quieter),
    act("mute", &["M"], Act::Mute),
    act("next-video", &[], Act::NextVideo),
    act("next-audio", &["B"], Act::NextAudio),
    act("audio-earlier", &["J"], Act::AudioEarlier),
    act("audio-later", &["K"], Act::AudioLater),
    act("audio-in-time", &[], Act::AudioInTime),
    act("next-subtitle", &["V"], Act::NextSubtitle),
    act("toggle-subtitles", &["Shift+V"], Act::ToggleSubtitles),
    act("subtitle-earlier", &["G"], Act::SubtitleEarlier),
    act("subtitle-later", &["H"], Act::SubtitleLater),
    act("subtitle-in-time", &[], Act::SubtitleInTime),
    act("next-fit", &["A", "Z"], Act::NextFit),
    act("black-bars", &["C"], Act::BlackBars),
    act("next-aspect", &["Shift+A"], Act::NextAspect),
    act("next-crop", &["Shift+C"], Act::NextCrop),
    act("zoom-in", &["Ctrl++"], Act::ZoomIn),
    act("zoom-out", &["Ctrl+-"], Act::ZoomOut),
    act("zoom-normal", &["Ctrl+0"], Act::ZoomNormal),
    act("turn-right", &["Alt+R"], Act::TurnRight),
    act("turn-left", &["Ctrl+Shift+R"], Act::TurnLeft),
    act("mirror", &[], Act::Mirror),
    act("flip", &[], Act::Flip),
    act("combs", &["D"], Act::Combs),
    act("picture", &["Ctrl+E"], Act::Picture),
    act("improve", &["W"], Act::Improve),
    act("save-picture", &["Shift+S"], Act::SavePicture),
    act("show-picture", &["Shift+O"], Act::ShowPicture),
    act("sound", &["Ctrl+Shift+E"], Act::Sound),
    act("level", &["Shift+L"], Act::Level),
    act("subtitle-look", &["Ctrl+Alt+E"], Act::SubtitleLook),
    act("heard-now", &["Shift+H"], Act::HeardNow),
    act("read-now", &["Shift+J"], Act::ReadNow),
    act("full-screen", &["F", "F11"], Act::FullScreen),
    act("only-video", &["Ctrl+H"], Act::OnlyVideo),
    act("leave", &["Esc"], Act::Leave),
    act("show-list", &["Ctrl+L"], Act::ShowList),
    act("show-time", &["T"], Act::ShowTime),
    act("information", &["Ctrl+I"], Act::Information),
    act("media-information", &["Ctrl+Shift+I"], Act::MediaInformation),
    act("codec-information", &["Ctrl+J"], Act::CodecInformation),
    act("boss", &["Ctrl+Shift+B"], Act::Boss),
    act("open", &["Ctrl+O"], Act::Open),
    act("address", &["Ctrl+N"], Act::Address),
    act("paste-address", &["Ctrl+V"], Act::PasteAddress),
    act("save-video", &["Shift+R"], Act::SaveVideo),
    act("open-folder", &["Ctrl+F"], Act::OpenFolder),
    act("add-files", &[], Act::AddFiles),
    act("save-list", &["Ctrl+Y", "Ctrl+S"], Act::SaveList),
    act("add-subtitle", &[], Act::AddSubtitle),
    act("find-subtitles", &[], Act::FindSubtitles),
    act("headphones", &[], Act::Headphones),
    act("add-audio", &[], Act::AddAudio),
    act("recorder", &["Ctrl+Alt+R"], Act::Recorder),
    act("cut", &["Ctrl+X"], Act::Cut),
    act("cut-begin", &["I"], Act::CutBegin),
    act("cut-end", &["O"], Act::CutEnd),
    act("cast", &["Ctrl+D"], Act::Cast),
    act("convert", &["Ctrl+R", "Ctrl+K"], Act::Convert),
    act("plugins", &[], Act::Plugins),
    act("private", &[], Act::Private),
    act("forget", &[], Act::Forget),
    act("settings", &["Ctrl+P"], Act::Settings),
    act("menu-bar", &["F10", "Ctrl+M"], Act::MenuBar),
    act("icon-bar", &[], Act::IconBar),
    act("guide", &["F1"], Act::Guide),
    act("about", &["Shift+F1"], Act::About),
    act("quit", &["Ctrl+Q"], Act::Quit),
];

/// Keys without a letter of their own, by the names used here.
const NAMED: [(Key, &str); 26] = [
    (Key::LeftArrow, "Left"),
    (Key::RightArrow, "Right"),
    (Key::UpArrow, "Up"),
    (Key::DownArrow, "Down"),
    (Key::Escape, "Esc"),
    (Key::Return, "Enter"),
    (Key::Tab, "Tab"),
    (Key::Backspace, "Backspace"),
    (Key::Delete, "Delete"),
    (Key::Insert, "Insert"),
    (Key::Home, "Home"),
    (Key::End, "End"),
    (Key::PageUp, "PageUp"),
    (Key::PageDown, "PageDown"),
    (Key::F1, "F1"),
    (Key::F2, "F2"),
    (Key::F3, "F3"),
    (Key::F4, "F4"),
    (Key::F5, "F5"),
    (Key::F6, "F6"),
    (Key::F7, "F7"),
    (Key::F8, "F8"),
    (Key::F9, "F9"),
    (Key::F10, "F10"),
    (Key::F11, "F11"),
    (Key::F12, "F12"),
];

/// "Ctrl+Shift+N" for what was pressed. `None`: nothing that could be a shortcut, such as Ctrl alone.
pub fn name(text: &str, control: bool, shift: bool, alt: bool) -> Option<String> {
    let named = NAMED.iter().find(|(key, _)| text == SharedString::from(*key).as_str());
    let (key, shift) = if let Some((_, name)) = named {
        ((*name).to_string(), shift)
    } else if text == " " {
        ("Space".into(), shift)
    } else {
        let mut letters = text.chars();
        let letter = letters.next().filter(|_| letters.next().is_none())?;
        // (The other special keys of Slint are among the letters for private use.)
        if letter.is_control() || letter.is_whitespace() || ('\u{e000}'..='\u{f8ff}').contains(&letter) {
            return None;
        }
        // Where + and = lie depends on the keyboard: the sign counts, not whether Shift was needed for it.
        (letter.to_uppercase().collect(), shift && letter.is_alphabetic())
    };
    let parts = [(control, "Ctrl+"), (shift, "Shift+"), (alt, "Alt+")];
    let before: String = parts.into_iter().filter(|(held, _)| *held).map(|(_, name)| name).collect();
    // (The table has Ctrl+Alt, never Alt+Ctrl; Shift lies between them.)
    Some(before + &key)
}

/// The name of a key as it is written on keyboards in this language.
pub fn shown(key: &str, language: &str) -> String {
    let (mut rest, mut text) = (key, String::new());
    for (name, german) in [("Ctrl+", "Strg+"), ("Shift+", "Umschalt+"), ("Alt+", "Alt+")] {
        if let Some(after) = rest.strip_prefix(name).filter(|after| !after.is_empty()) {
            text += if language == "de" { german } else { name };
            rest = after;
        }
    }
    let key = match (rest, language) {
        ("Left", _) => "←",
        ("Right", _) => "→",
        ("Up", _) => "↑",
        ("Down", _) => "↓",
        ("Space", "hu") => "Szóköz",
        ("Space", "de") => "Leertaste",
        ("Delete", "de") => "Entf",
        ("Insert", "de") => "Einfg",
        ("Home", "de") => "Pos1",
        ("End", "de") => "Ende",
        ("PageUp", "de") => "Bild↑",
        ("PageDown", "de") => "Bild↓",
        ("PageUp", _) => "Page Up",
        ("PageDown", _) => "Page Down",
        ("Backspace", "de") => "Rücktaste",
        (other, _) => other,
    };
    text + key
}

/// The usual keys with the changes of the user, which are all that the settings hold.
#[derive(Default)]
pub struct Keys {
    changed: BTreeMap<String, Vec<String>>,
}

impl Keys {
    pub fn new(changed: BTreeMap<String, Vec<String>>) -> Keys {
        Keys { changed }
    }

    pub fn changed(&self) -> &BTreeMap<String, Vec<String>> {
        &self.changed
    }

    /// The keys of a command. (A new version may use one for something else that the user has given to another command: it stays there.)
    pub fn of(&self, id: &str) -> Vec<String> {
        self.changed.get(id).cloned().unwrap_or_else(|| {
            let taken = |key: &str| self.changed.values().flatten().any(|other| other == key);
            let command = COMMANDS.iter().find(|command| command.id == id);
            let usual = command.map(|command| command.usual).unwrap_or_default();
            usual.iter().filter(|key| !taken(key)).map(|key| (*key).into()).collect()
        })
    }

    pub fn find(&self, key: &str) -> Option<&'static Command> {
        COMMANDS.iter().find(|command| self.of(command.id).iter().any(|other| other == key))
    }

    /// This key and no other one for this command (`None`: none at all). Whoever had it before has it no longer.
    pub fn set(&mut self, id: &str, key: Option<&str>) {
        if let Some((key, before)) = key.and_then(|key| Some((key, self.find(key)?))) {
            let left = self.of(before.id).into_iter().filter(|other| other != key).collect();
            self.changed.insert(before.id.into(), left);
        }
        self.changed.insert(id.into(), key.map(String::from).into_iter().collect());
        self.changed.retain(|id, keys| {
            let command = COMMANDS.iter().find(|command| command.id == id);
            command.is_some_and(|command| command.usual != &keys[..])
        });
    }

    pub fn reset(&mut self) {
        self.changed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, control: bool, shift: bool, alt: bool) -> Option<Wish> {
        let name = name(&SharedString::from(key), control, shift, alt)?;
        Keys::default().find(&name).map(|command| command.wish)
    }

    #[test]
    fn arrows_jump_like_in_vlc() {
        let right = |control, shift, alt| press(Key::RightArrow, control, shift, alt);
        assert_eq!(right(false, false, false), Some(Wish::Jump(10.0)));
        assert_eq!(right(false, true, false), Some(Wish::Jump(3.0)));
        assert_eq!(right(false, false, true), Some(Wish::Jump(10.0)));
        assert_eq!(right(true, false, false), Some(Wish::Jump(60.0)));
        assert_eq!(right(true, false, true), Some(Wish::Jump(300.0)));
        assert_eq!(press(Key::LeftArrow, true, false, false), Some(Wish::Jump(-60.0)));
    }

    /// Those of VLC 3.0 (src/libvlc-module.c and its menus) for what both programs can do.
    #[test]
    fn the_same_keys_as_in_vlc() {
        let same = [
            ("Space", "toggle"),
            ("S", "stop"),
            ("N", "next-file"),
            ("P", "previous-file"),
            ("F", "full-screen"),
            ("Esc", "leave"),
            ("+", "faster"),
            ("-", "slower"),
            ("=", "normal-speed"),
            ("]", "faster"),
            ("[", "slower"),
            ("T", "show-time"),
            ("Ctrl+Up", "louder"),
            ("Ctrl+Down", "quieter"),
            ("M", "mute"),
            ("E", "frame-forward"),
            ("G", "subtitle-earlier"),
            ("H", "subtitle-later"),
            ("Shift+H", "heard-now"),
            ("Shift+J", "read-now"),
            ("J", "audio-earlier"),
            ("K", "audio-later"),
            ("R", "shuffle"),
            ("L", "repeat"),
            ("B", "next-audio"),
            ("V", "next-subtitle"),
            ("Shift+V", "toggle-subtitles"),
            ("A", "next-fit"),
            ("C", "black-bars"),
            ("D", "combs"),
            ("Shift+N", "next-chapter"),
            ("Shift+P", "previous-chapter"),
            ("Shift+S", "save-picture"),
            ("Shift+R", "save-video"),
            ("F11", "full-screen"),
            ("F1", "guide"),
            ("Shift+F1", "about"),
            ("Ctrl+B", "bookmark"),
            ("Ctrl+E", "picture"),
            ("Ctrl+F", "open-folder"),
            ("Ctrl+H", "only-video"),
            ("Ctrl+I", "information"),
            ("Ctrl+L", "show-list"),
            ("Ctrl+N", "address"),
            ("Ctrl+O", "open"),
            ("Ctrl+P", "settings"),
            ("Ctrl+Q", "quit"),
            ("Ctrl+R", "convert"),
            ("Ctrl+T", "ask-time"),
            ("Ctrl+V", "paste-address"),
            ("Ctrl+Y", "save-list"),
        ];
        for (key, id) in same {
            assert_eq!(Keys::default().find(key).map(|command| command.id), Some(id), "{key}");
        }
    }

    /// Whoever has given a key to a command keeps it there, also when a new version uses it for something else.
    #[test]
    fn a_key_of_the_user_is_not_taken_by_a_new_version() {
        let keys = Keys::new([("stop".to_string(), vec!["D".to_string()])].into());
        assert_eq!(keys.find("D").map(|command| command.id), Some("stop"));
        assert!(keys.of("combs").is_empty());
        assert_eq!(keys.of("next-fit"), ["A", "Z"]);
    }

    #[test]
    fn names_of_what_was_pressed() {
        assert_eq!(name("n", false, true, false).as_deref(), Some("Shift+N"));
        assert_eq!(name("N", true, true, true).as_deref(), Some("Ctrl+Shift+Alt+N"));
        // On one keyboard + needs Shift, on another one it does not.
        assert_eq!(name("+", false, true, false).as_deref(), Some("+"));
        assert_eq!(name("ő", false, false, false).as_deref(), Some("Ő"));
        assert_eq!(name(&SharedString::from(Key::Control), true, false, false), None);
        assert_eq!(name("", false, false, false), None);
    }

    #[test]
    fn no_key_is_there_twice() {
        let mut all: Vec<&str> = COMMANDS.iter().flat_map(|command| command.usual).copied().collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn a_key_moves_to_its_new_command() {
        let mut keys = Keys::default();
        keys.set("stop", Some("F"));
        assert_eq!(keys.of("stop"), ["F"]);
        // Full screen keeps its other one.
        assert_eq!(keys.of("full-screen"), ["F11"]);
        assert_eq!(keys.find("S").map(|command| command.id), None);
        keys.set("stop", None);
        assert!(keys.of("stop").is_empty());
        // Back to what is usual: nothing to remember.
        keys.set("stop", Some("S"));
        assert_eq!(keys.changed().keys().collect::<Vec<_>>(), ["full-screen"]);
    }

    #[test]
    fn keys_are_written_as_on_the_keyboard() {
        assert_eq!(shown("Ctrl+Shift+Left", "de"), "Strg+Umschalt+←");
        assert_eq!(shown("Space", "hu"), "Szóköz");
        assert_eq!(shown("Ctrl++", "en"), "Ctrl++");
        assert_eq!(shown("+", "de"), "+");
    }
}
