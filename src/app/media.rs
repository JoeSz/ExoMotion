//! The window with what is written in the file, and with its codecs. (What is in it: src/media.rs.)
use super::App;
use crate::media::{codecs, general, Line};
use crate::player::State;
use crate::{MainWindow, MediaLine, MediaWindow, MediaWords};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Shown {
    window: MediaWindow,
    /// "General", and "Codecs".
    lines: [Rc<VecModel<MediaLine>>; 2],
    looked: Cell<Instant>,
}

fn for_window(words: &MediaWords, lines: &[Line]) -> Vec<MediaLine> {
    let name = |line: &Line| {
        let name = words.invoke_name(line.word.as_str().into());
        // (What nobody knows: "zebra" is "Zebra".)
        let mut letters = name.chars();
        let name: String =
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
        line.number.map_or(name.clone(), |number| format!("{name} {number}"))
    };
    let value = |line: &Line| -> SharedString {
        if line.word != "marked" {
            return line.value.as_str().into();
        }
        let marks: Vec<_> =
            line.value.split(',').map(|mark| words.invoke_name(mark.into()).to_string()).collect();
        marks.join(", ").into()
    };
    lines.iter().map(|line| MediaLine { name: name(line).into(), value: value(line) }).collect()
}

/// Only what is different: what the user has marked somewhere else stays marked.
fn fill(model: &VecModel<MediaLine>, new: Vec<MediaLine>) {
    if model.row_count() != new.len() {
        return model.set_vec(new);
    }
    for (at, line) in new.into_iter().enumerate() {
        if model.row_data(at).as_ref() != Some(&line) {
            model.set_row_data(at, line);
        }
    }
}

impl Shown {
    fn fill(&self, state: &State) {
        self.looked.set(Instant::now());
        let words = self.window.global::<MediaWords>();
        let both = [for_window(&words, &general(state)), for_window(&words, &codecs(state))];
        let text = |line: &MediaLine| {
            if line.value.is_empty() {
                format!("\n{}", line.name)
            } else {
                format!("{}: {}", line.name, line.value)
            }
        };
        let whole = both.iter().flatten().map(text).collect::<Vec<_>>().join("\n");
        self.window.set_whole(whole.trim_start().into());
        self.window.set_name(state.title().into());
        for (model, lines) in self.lines.iter().zip(both) {
            fill(model, lines);
        }
    }
}

impl App {
    pub fn show_media(&self, main: &MainWindow, with_codecs: bool) {
        let state = self.player.state();
        if state.file.is_none() {
            return;
        }
        let mut borrowed = self.media.borrow_mut();
        if borrowed.is_none() {
            let Ok(window) = MediaWindow::new() else { return };
            let lines = [Rc::new(VecModel::default()), Rc::new(VecModel::default())];
            window.set_media(ModelRc::from(lines[0].clone()));
            window.set_codecs(ModelRc::from(lines[1].clone()));
            let weak = window.as_weak();
            window.on_done(move || {
                if let Some(window) = weak.upgrade() {
                    let _ = window.hide();
                }
            });
            *borrowed = Some(Shown { window, lines, looked: Cell::new(Instant::now()) });
        }
        let Some(shown) = &*borrowed else { return };
        super::skins::dress_all_parts(&shown.window);
        shown.window.set_app_icon(main.get_app_icon());
        shown.window.set_shows_codecs(with_codecs);
        shown.fill(&state);
        if let Err(err) = shown.window.show() {
            eprintln!("exomotion: media information: {err}");
        }
    }

    pub fn dress_media(&self) {
        self.media.borrow().iter().for_each(|shown| super::skins::dress_all_parts(&shown.window));
    }

    /// Another file, or other numbers: once a second, while the window is open.
    pub fn watch_media(&self, main: &MainWindow, state: &State) {
        let borrowed = self.media.borrow();
        let Some(shown) = borrowed.as_ref().filter(|shown| shown.window.window().is_visible()) else {
            return;
        };
        // (After the boss key nobody reads there what was seen.)
        if main.get_hidden_name() {
            let _ = shown.window.hide();
        } else if shown.looked.get().elapsed() > Duration::from_secs(1) {
            shown.fill(state);
        }
    }
}
