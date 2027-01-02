//! Film card: an example of a plugin of ExoMotion. Take it as a start for one of your own; everything it does is in this file.
//!
//! It has two actions (plugin.toml gives them their names in the menu):
//!   card   shows the name, the folder and the size of the open film, and where you are in it
//!   check  reads the file to its end and tells whether that was possible, for instance after copying it from an old disk
//! It only reads the film that is open. It changes nothing and does not use the network.
//!
//! How it talks with ExoMotion: one message in each line, as JSON (all of them: docs/plugins.md).
//!   ExoMotion:    {"type":"run","action":"card","path":"/films/a.mkv","position":12.5}
//!   this program: {"type":"text","text":"..."}   and then   {"type":"done"}
#![cfg_attr(windows, windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let Ok(message) = serde_json::from_str::<Value>(&line?) else { continue };
        if message["type"] != "run" {
            continue;
        }
        let film = Path::new(message["path"].as_str().unwrap_or_default());
        let result = match message["action"].as_str() {
            Some("card") => card(film, message["position"].as_f64().unwrap_or_default()),
            Some("check") => check(film),
            _ => Err(io::Error::other("this action is not known")),
        };
        match result {
            Ok(text) => {
                answer(&json!({ "type": "text", "text": text }))?;
                answer(&json!({ "type": "done" }))?;
            }
            Err(error) => answer(&json!({ "type": "failed", "reason": error.to_string() }))?,
        }
    }
    Ok(())
}

/// One line to ExoMotion, at once.
fn answer(message: &Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{message}")?;
    out.flush()
}

/// What is shown in the window.
fn card(film: &Path, position: f64) -> io::Result<String> {
    let name = film.file_name().unwrap_or_default().to_string_lossy();
    let folder = film.parent().unwrap_or(film).display();
    let size = megabytes(film.metadata()?.len());
    Ok(format!("{name}\n\nFolder: {folder}\nSize: {size}\nYou are at: {}", clock(position)))
}

/// Reads everything once, and tells ExoMotion how far it is.
fn check(film: &Path) -> io::Result<String> {
    let mut file = File::open(film)?;
    let whole = file.metadata()?.len();
    let (mut piece, mut done, mut told) = (vec![0; 1_000_000], 0, 0);
    loop {
        let count = file.read(&mut piece)?;
        if count == 0 {
            break;
        }
        done += count as u64;
        // (Once for each percent is enough.)
        let percent = done * 100 / whole.max(1);
        if percent > told {
            told = percent;
            answer(&json!({ "type": "progress", "value": percent as f64 / 100.0 }))?;
        }
    }
    Ok(format!("The file can be read to its end: {}.", megabytes(done)))
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// 3725 seconds are "1:02:05".
fn clock(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    format!("{}:{:02}:{:02}", all / 3600, all / 60 % 60, all % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_and_the_check() {
        let film = std::env::temp_dir().join(format!("film-card-{}.mkv", std::process::id()));
        std::fs::write(&film, vec![7; 2_500_000]).unwrap();
        let text = card(&film, 3725.9).unwrap();
        assert!(
            text.starts_with("film-card-") && text.contains("Size: 2.5 MB") && text.ends_with("at: 1:02:05"),
            "{text}"
        );
        assert_eq!(check(&film).unwrap(), "The file can be read to its end: 2.5 MB.");
        std::fs::remove_file(&film).unwrap();
        assert!(card(&film, 0.0).is_err() && check(&film).is_err());
    }
}
