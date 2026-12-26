//! ExoMotion: a video player with two modes: with menu and bars, or only the video.
#![cfg_attr(windows, windows_subsystem = "windows")]
// (The C++ part of src/picture/qt.rs is one long macro.)
#![recursion_limit = "4096"]

mod app;
mod files;
mod info;
mod keys;
mod mpv;
mod picture;
mod player;
mod playlist;
mod settings;
mod tracks;

slint::include_modules!();

fn main() {
    let files: Vec<String> =
        std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    if files.iter().any(|arg| arg == "--version") {
        println!("ExoMotion {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Err(err) = app::run(files) {
        eprintln!("exomotion: {err}");
        std::process::exit(1);
    }
}
