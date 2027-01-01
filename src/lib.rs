//! ExoMotion: a video player with two modes: with menu and bars, or only the video.
// The whole program is this library; src/main.rs is the file that is clicked. On Linux that one loads it only when it runs, so that it can
// still say something when Qt is missing (src/starter.rs).
// (The C++ part of src/picture/qt.rs is one long macro.)
#![recursion_limit = "4096"]

mod app;
mod decoder;
mod drawn_bar;
mod files;
mod fonts;
mod hdr;
#[cfg(windows)]
mod hotkey;
#[cfg(target_os = "linux")]
#[path = "hotkey_x11.rs"]
mod hotkey;
mod improve;
mod info;
mod integrate;
mod keys;
mod live;
#[cfg(windows)]
mod load_mpv;
mod look;
mod media;
mod media_keys;
mod memory;
mod mpv;
mod noise;
mod notify;
mod one_instance;
mod painter;
mod picture;
mod player;
mod playlist;
mod plugins;
mod preview;
mod settings;
mod setup;
mod shapes;
mod sound;
mod subtitles;
mod talk;
mod talk_cast;
mod talk_cutter;
#[cfg(any(windows, target_os = "linux"))]
mod talk_recorder;
mod talk_remote;
mod toolbar;
mod tracks;
mod unzip;
mod update;
mod web;
mod wheel;

use media_keys::Order;

// (The skins are those of all Exo programs.)
use exocommon::skin;

slint::include_modules!();
exocommon::settings_window!(SettingsWindow);
exocommon::tray_icon!();
exocommon::common_look!(
    MainWindow,
    SettingsWindow,
    AboutWindow,
    ConvertWindow,
    MediaWindow,
    RecorderWindow,
    SetupWindow,
    TextWindow
);

/// A mistake in the program itself: what and where is written beside the settings. (On Windows it would be seen nowhere.)
fn write_down_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |what| {
        if let Some(place) = settings::crash_file() {
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            let trace = std::backtrace::Backtrace::force_capture();
            let version = env!("CARGO_PKG_VERSION");
            let _ =
                std::fs::write(place, format!("ExoMotion {version}, thread {thread}: {what}\n\n{trace}\n"));
        }
        usual(what);
    }));
}

/// Linux: called by the starter. The result is the exit code of the program.
#[cfg(target_os = "linux")]
#[no_mangle]
pub extern "C" fn exomotion_main() -> i32 {
    main();
    0
}

pub fn main() {
    write_down_crashes();
    let files: Vec<String> =
        std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    if files.iter().any(|arg| arg == "--version") {
        println!("ExoMotion {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // (Before there is a second thread.)
    exocommon::own_menus();
    #[cfg(windows)]
    std::thread::spawn(|| update::clean_up(&integrate::program_file()));
    // (Before anything is opened: what lay at an old place comes along now.)
    settings::open_storage(std::env::var_os(app::AGAIN).is_some());
    let settings = settings::Settings::load();
    #[cfg(target_os = "linux")]
    if settings.draw_by_processor && std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
        // SAFETY: there is no other thread yet.
        unsafe { std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1") };
    }
    let (send, orders) = std::sync::mpsc::channel();
    // (Without mpv this program loads it and starts itself again: the new one must not hand its files back to it.)
    if settings.is_alone() && mpv::is_there() {
        match one_instance::claim(&files) {
            one_instance::Claim::Handed => return,
            one_instance::Claim::Primary(listener) => {
                let send = send.clone();
                listener.serve(move |files| {
                    let order = if files.is_empty() { Order::Show } else { Order::Open(files) };
                    let _ = send.send(order);
                });
            }
            one_instance::Claim::Alone => {}
        }
    }
    if let Err(err) = app::run(files, settings, send, orders) {
        eprintln!("exomotion: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    /// The menus of the right mouse button are those of the menu bar.
    #[test]
    fn both_menus_are_the_same() {
        let window = include_str!("../ui/main.slint").replace("\r\n", "\n");
        let menu = |name: &str, indent: &str| {
            let begin = format!("\n{indent}Menu {{\n{indent}    title: @tr(\"{name}\");\n");
            let from = window.find(&begin).unwrap_or_else(|| panic!("no menu {name}"));
            let end = window[from..].find(&format!("\n{indent}}}\n")).unwrap();
            window[from..from + end].lines().map(str::trim).collect::<Vec<_>>().join("\n")
        };
        for name in ["Video", "Audio", "Subtitles"] {
            assert_eq!(menu(name, &" ".repeat(8)), menu(name, &" ".repeat(20)), "{name}");
        }
    }
}
