//! ExoMotion: the file that is started. The program itself is in lib.rs.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
mod starter;

fn main() {
    #[cfg(target_os = "linux")]
    starter::main();
    #[cfg(not(target_os = "linux"))]
    exomotion_app::main();
}
