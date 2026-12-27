// An example of a plugin that is a program of its own: cargo build --release -p example-program
// It reads messages from its input and writes messages to its output: one JSON object in each line (docs/plugins.md).
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

fn say(message: Value) {
    println!("{message}");
    let _ = std::io::stdout().flush();
}

fn main() {
    let (send, messages) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            // (What is not a message is left out.)
            let message = serde_json::from_str::<Value>(&line);
            if message.is_ok_and(|message| send.send(message).is_err()) {
                break;
            }
        }
    });
    // When the input ends, ExoMotion does not need this program any more.
    while let Ok(message) = messages.recv() {
        if message["type"] != "run" {
            continue;
        }
        match message["action"].as_str().unwrap_or_default() {
            "describe" => {
                let (path, position) = (message["path"].as_str().unwrap_or_default(), &message["position"]);
                say(json!({ "type": "text", "text": format!("{path}\n\nat {position} seconds") }));
                say(json!({ "type": "done" }));
            }
            "slow" => {
                let mut stopped = false;
                for step in 0..100 {
                    say(json!({ "type": "progress", "value": f64::from(step) / 100.0 }));
                    match messages.recv_timeout(Duration::from_millis(100)) {
                        Ok(message) => stopped = message["type"] == "cancel",
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    if stopped {
                        break;
                    }
                }
                say(json!({ "type": if stopped { "cancelled" } else { "done" } }));
            }
            other => say(json!({ "type": "failed", "reason": format!("unknown action: {other}") })),
        }
    }
}
