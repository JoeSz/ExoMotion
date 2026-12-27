//! Subtitles from the internet, a program of its own (docs/plugins.md). It only does something when it is asked to: it tells OpenSubtitles.com the
//! fingerprint of the file, or the words that the user sees in the window, and never the name of the file or where it is.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod fingerprint;
mod save;
mod service;
#[path = "../../src/talk.rs"]
mod talk;
#[path = "../../src/talk_subtitles.rs"]
mod talk_subtitles;

use service::{Problem, Service};
use std::io::{BufRead, Write};
use std::path::Path;
use talk_subtitles::{Answer, Order, Why};

fn say(answer: &Answer) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
}

fn search(service: &Service, path: &str, words: &str, languages: &[String]) -> Result<Answer, Problem> {
    let print = Some(path).filter(|path| !path.is_empty()).and_then(|path| fingerprint::of(Path::new(path)));
    let mut subtitles = match print {
        Some(print) => service.search(Some(&print), "", languages)?,
        None => Vec::new(),
    };
    if subtitles.is_empty() && !words.trim().is_empty() {
        subtitles = service.search(None, words, languages)?;
    }
    Ok(Answer::Found { subtitles })
}

fn take(service: &Service, order: Order) -> Result<Answer, Problem> {
    let Order::Take { id, language, path, words, instead } = order else { unreachable!() };
    let (content, left) = service.take(id)?;
    let film = Some(Path::new(&path)).filter(|path| path.is_file());
    let file = save::save(film, &words, &language, Path::new(&instead), &content);
    let file = file.map_err(|err| (Why::Write, err.to_string()))?;
    Ok(Answer::Taken { path: file.to_string_lossy().into_owned(), left })
}

fn main() {
    let service = Service::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        // (What it does not know is left out.)
        let answer = match talk::unpack::<Order>(&line) {
            Some(Order::Search { path, words, languages }) => search(&service, &path, &words, &languages),
            Some(order @ Order::Take { .. }) => take(&service, order),
            None => continue,
        };
        say(&answer.unwrap_or_else(|(why, reason)| Answer::Failed { why, reason }));
    }
}
