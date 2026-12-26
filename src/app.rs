//! Connects the window with the player.
use crate::picture::{self, Area};
use crate::player::{clock, name, Player, LOUDER};
use crate::settings::Settings;
use crate::{Act, MainWindow, Words};
use slint::platform::Key;
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wish {
    Act(Act),
    Jump(f64),
}

/// The keys of VLC, as far as there is something for them.
fn wish(text: &str, control: bool, shift: bool, alt: bool) -> Option<Wish> {
    let is = |key: Key| text == SharedString::from(key).as_str();
    let direction = if is(Key::LeftArrow) {
        -1.0
    } else if is(Key::RightArrow) {
        1.0
    } else {
        0.0
    };
    if direction != 0.0 {
        let seconds = match (control, shift, alt) {
            (false, false, false) | (false, false, true) => 10.0,
            (false, true, false) => 3.0,
            (true, false, false) => 60.0,
            (true, false, true) => 300.0,
            _ => return None,
        };
        return Some(Wish::Jump(direction * seconds));
    }
    let act = match (text.to_lowercase().as_str(), control, alt) {
        ("o", true, false) => Act::Open,
        ("q", true, false) => Act::Quit,
        ("h", true, false) => Act::OnlyVideo,
        (_, true, _) | (_, _, true) => return None,
        (" ", ..) => Act::Toggle,
        ("s", ..) => Act::Stop,
        ("m", ..) => Act::Mute,
        ("f", ..) => Act::FullScreen,
        ("]" | "+", ..) => Act::Faster,
        ("[" | "-", ..) => Act::Slower,
        ("=", ..) => Act::NormalSpeed,
        _ if is(Key::F11) => Act::FullScreen,
        _ if is(Key::Escape) => Act::Leave,
        _ if is(Key::UpArrow) => Act::Louder,
        _ if is(Key::DownArrow) => Act::Quieter,
        _ => return None,
    };
    Some(Wish::Act(act))
}

struct App {
    window: slint::Weak<MainWindow>,
    player: Arc<Player>,
    /// Where the last file was, for the file dialog.
    folder: RefCell<Option<PathBuf>>,
}

impl App {
    fn act(self: &Rc<App>, what: Act) {
        let Some(window) = self.window.upgrade() else { return };
        let player = &self.player;
        match what {
            Act::Toggle => player.toggle(),
            Act::Stop => player.stop(),
            Act::Open => self.choose(&window),
            Act::Back => player.jump(-10.0),
            Act::Forward => player.jump(10.0),
            Act::Louder => player.change_volume(LOUDER),
            Act::Quieter => player.change_volume(-LOUDER),
            Act::Mute => player.toggle_mute(),
            Act::Faster => player.change_speed(true),
            Act::Slower => player.change_speed(false),
            Act::NormalSpeed => player.set_speed(1.0),
            Act::OnlyVideo => {
                // In full screen the bars are gone anyway: there it means "back to the window with them".
                if window.get_full() {
                    window.set_full(false);
                    window.set_only_video(false);
                } else {
                    window.set_only_video(!window.get_only_video());
                }
            }
            Act::FullScreen => window.set_full(!window.get_full()),
            Act::Leave => {
                if window.get_full() {
                    window.set_full(false);
                } else {
                    window.set_only_video(false);
                }
            }
            Act::Quit => {
                let _ = slint::quit_event_loop();
            }
        }
        self.refresh();
    }

    /// The file dialog of the system; the window goes on meanwhile.
    fn choose(self: &Rc<App>, window: &MainWindow) {
        let words = window.global::<Words>();
        let mut dialog = rfd::AsyncFileDialog::new()
            .add_filter(words.invoke_videos(), &ENDINGS)
            .add_filter(words.invoke_all_files(), &["*"]);
        if let Some(folder) = &*self.folder.borrow() {
            dialog = dialog.set_directory(folder);
        }
        let app = self.clone();
        let asked = slint::spawn_local(async move {
            if let Some(file) = dialog.pick_file().await {
                app.open(vec![file.path().to_path_buf()]);
            }
        });
        if let Err(err) = asked {
            eprintln!("exomotion: file dialog: {err}");
        }
    }

    fn open(&self, files: Vec<PathBuf>) {
        let Some(first) = files.first() else { return };
        *self.folder.borrow_mut() = first.parent().map(PathBuf::from);
        let files: Vec<String> = files.iter().map(|file| file.to_string_lossy().into_owned()).collect();
        self.player.open(&files);
    }

    /// Shows the state of the player.
    fn refresh(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let state = self.player.state();
        window.set_loaded(state.file.is_some());
        window.set_playing(state.file.is_some() && !state.paused && !state.ended);
        window.set_muted(state.muted);
        window.set_duration(state.duration as f32);
        window.set_volume(state.volume as f32);
        if !window.get_dragging() {
            window.set_position(state.position as f32);
        }
        let position = if window.get_dragging() { f64::from(window.get_position()) } else { state.position };
        window.set_times(match (state.file.is_some(), state.duration > 0.0) {
            (false, _) => SharedString::new(),
            (true, false) => clock(position).into(),
            (true, true) => format!("{} / {}", clock(position), clock(state.duration)).into(),
        });
        let normal = (state.speed - 1.0).abs() < 0.001;
        window.set_speed(if normal { SharedString::new() } else { format!("{}×", state.speed).into() });
        window.set_file_name(state.file.as_deref().map(name).unwrap_or_default().into());
        let message = state.error.map(|reason| {
            let file = name(&self.player.last().unwrap_or_default());
            window.global::<Words>().invoke_cannot_play(file.into(), reason.into())
        });
        window.set_message(message.unwrap_or_default());
    }

    /// Tells the picture where it belongs.
    fn place(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let (size, scale) = (window.window().size(), window.window().scale_factor());
        let (width, height) = (size.width as f32 / scale, size.height as f32 / scale);
        // The menu bar lies above what the .slint file knows of.
        let menu = (height - window.get_content_height()).max(0.0);
        picture::place(
            &self.player,
            Area {
                y: menu + window.get_picture_y(),
                height: window.get_picture_height(),
                window_width: width,
                window_height: height,
            },
        );
    }
}

/// For the file dialog. (mpv finds out by itself what a file is; "All files" shows the rest.)
const ENDINGS: [&str; 33] = [
    "mkv", "mp4", "m4v", "avi", "mpg", "mpeg", "webm", "mov", "ts", "m2ts", "mts", "vob", "wmv", "asf",
    "flv", "3gp", "ogv", "ogm", "mxf", "divx", "rm", "rmvb", "mp3", "flac", "ogg", "opus", "m4a", "aac",
    "wav", "wma", "ac3", "dts", "m3u8",
];

pub fn run(files: Vec<String>) -> Result<(), String> {
    picture::prepare()?;
    let window = MainWindow::new().map_err(|err| err.to_string())?;
    picture::numbers_for_mpv();
    let settings = Settings::load();
    window.set_only_video(settings.only_video);
    window.set_volume(settings.volume as f32);
    let player = match Player::start(settings.volume) {
        Ok(player) => player,
        Err(err) => {
            eprintln!("exomotion: mpv: {err}");
            window.set_usable(false);
            window.set_only_video(false);
            window.set_message(window.global::<Words>().invoke_no_mpv(cfg!(windows)));
            return window.run().map_err(|err| err.to_string());
        }
    };
    picture::attach(&window, &player)?;
    let app = Rc::new(App { window: window.as_weak(), player: player.clone(), folder: RefCell::default() });
    if !files.is_empty() {
        player.open(&files);
    }

    let on = app.clone();
    window.on_act(move |what| on.act(what));
    let on = app.clone();
    window.on_key(move |text, control, shift, alt| {
        match wish(&text, control, shift, alt) {
            Some(Wish::Act(what)) => on.act(what),
            Some(Wish::Jump(seconds)) => on.player.jump(seconds),
            None => return false,
        }
        true
    });
    let on = app.clone();
    window.on_drag(move |to| on.player.drag(f64::from(to)));
    let on = app.clone();
    window.on_go_to(move |to| on.player.go_to(f64::from(to)));
    let on = app.clone();
    window.on_set_volume(move |to| on.player.set_volume(f64::from(to)));
    let on = app.clone();
    window.on_wheel(move |by| {
        if by != 0.0 {
            on.player.change_volume(LOUDER.copysign(f64::from(by)));
            on.refresh();
        }
    });
    let on = app.clone();
    window.on_dropped(move |data| {
        let files = data.file_paths().map(|paths| paths.map(|path| path.to_path_buf()).collect());
        on.open(files.unwrap_or_default());
    });
    let on = app.clone();
    window.on_area_changed(move || on.place());

    let on = app.clone();
    let clockwork = slint::Timer::default();
    clockwork.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || on.refresh());
    // Once the window has its size.
    let on = app.clone();
    slint::Timer::single_shot(Duration::from_millis(1), move || on.place());

    window.show().map_err(|err| err.to_string())?;
    let ended = slint::run_event_loop();
    // First what matters: the rest is only tidying up.
    Settings { only_video: window.get_only_video(), volume: player.state().volume }.save();
    clockwork.stop();
    picture::detach();
    let hidden = window.hide();
    ended.and(hidden).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key) -> SharedString {
        key.into()
    }

    #[test]
    fn arrows_jump_like_in_vlc() {
        let right = key(Key::RightArrow);
        let jump = |control, shift, alt| wish(&right, control, shift, alt);
        assert_eq!(jump(false, false, false), Some(Wish::Jump(10.0)));
        assert_eq!(jump(false, true, false), Some(Wish::Jump(3.0)));
        assert_eq!(jump(false, false, true), Some(Wish::Jump(10.0)));
        assert_eq!(jump(true, false, false), Some(Wish::Jump(60.0)));
        assert_eq!(jump(true, false, true), Some(Wish::Jump(300.0)));
        assert_eq!(wish(&key(Key::LeftArrow), true, false, false), Some(Wish::Jump(-60.0)));
    }

    #[test]
    fn letters_with_ctrl_are_other_keys() {
        assert_eq!(wish("s", false, false, false), Some(Wish::Act(Act::Stop)));
        assert_eq!(wish("s", true, false, false), None);
        assert_eq!(wish("F", false, true, false), Some(Wish::Act(Act::FullScreen)));
        assert_eq!(wish("h", true, false, false), Some(Wish::Act(Act::OnlyVideo)));
        assert_eq!(wish(&key(Key::Escape), false, false, false), Some(Wish::Act(Act::Leave)));
        assert_eq!(wish("x", false, false, false), None);
    }
}
