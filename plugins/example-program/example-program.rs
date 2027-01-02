//! An example of a plugin that is a program of its own. Take it as a start for yours: everything it does is in this file.
//!
//! ExoMotion starts it and writes one message in each line, this program answers in the same way (JSON; all messages: docs/plugins.md):
//!     {"type":"run","action":"describe","path":"/films/a.mkv","position":12.5}
//!     {"type":"text","text":"..."}
//!     {"type":"done"}
//! Which actions there are, and how they are called in the menu, is in plugin.toml.
#![cfg_attr(windows, windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::io::Write;
use std::time::Duration;

/// One message to ExoMotion, sent at once.
fn say(message: Value) {
    println!("{message}");
    let _ = std::io::stdout().flush();
}

fn main() {
    // One line after the other, until ExoMotion does not need this program any more.
    for line in std::io::stdin().lines().map_while(Result::ok) {
        // What is not a message, or one that is not meant for us, is left out.
        let message: Value = serde_json::from_str(&line).unwrap_or_default();
        if message["type"] != "run" {
            continue;
        }
        match message["action"].as_str().unwrap_or_default() {
            // Gives a text, which ExoMotion shows in a window.
            "describe" => {
                let (file, seconds) = (message["path"].as_str().unwrap_or_default(), &message["position"]);
                say(json!({ "type": "text", "text": format!("{file}\n\nat {seconds} seconds") }));
            }
            // Takes its time, and tells how far it is. (When the user stops it, ExoMotion ends this program after two seconds.)
            "slow" => {
                for step in 0..100 {
                    say(json!({ "type": "progress", "value": f64::from(step) / 100.0 }));
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            other => {
                say(json!({ "type": "failed", "reason": format!("unknown action: {other}") }));
                continue;
            }
        }
        say(json!({ "type": "done" }));
    }
}
