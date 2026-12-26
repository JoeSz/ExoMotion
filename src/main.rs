//! ExoMotion: a video player with two modes: with menu and bars, or only the video.
#![cfg_attr(windows, windows_subsystem = "windows")]
// (The C++ part of src/picture/qt.rs is one long macro.)
#![recursion_limit = "4096"]

mod app;
mod files;
mod info;
mod integrate;
mod keys;
#[cfg(windows)]
mod load_mpv;
mod look;
mod media_keys;
mod memory;
mod mpv;
mod one_instance;
mod picture;
mod player;
mod playlist;
mod preview;
mod settings;
mod sound;
mod subtitles;
mod tracks;

use media_keys::Order;

slint::include_modules!();

fn main() {
    let files: Vec<String> =
        std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    if files.iter().any(|arg| arg == "--version") {
        println!("ExoMotion {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let settings = settings::Settings::load();
    let (send, orders) = std::sync::mpsc::channel();
    // (Without mpv this program loads it and starts itself again: the new one must not hand its files back to it.)
    if settings.one_window && mpv::is_there() {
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
