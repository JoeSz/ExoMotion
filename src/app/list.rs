//! The playlist and the window: opening, what comes at the end of a file, the bar with the list.
use super::App;
use crate::files::{beside, unfold, write_list, SOUND, VIDEOS};
use crate::player::name;
use crate::playlist::{Playlist, Repeat};
use crate::{Entry, MainWindow, Words};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::channel;

/// So many of the files that were opened last are in the menu.
const IN_MENU: usize = 20;

impl App {
    /// Opens files, folders and playlists: a new list, which begins at once.
    pub fn open(&self, given: Vec<String>) {
        if !self.player.is_usable() {
            return;
        }
        let files = unfold(&given);
        let Some(first) = files.first().cloned() else { return };
        self.list.borrow_mut().replace(&files, Some(&first));
        self.looking.take();
        if files.len() == 1 && files == given && self.settings.borrow().with_folder {
            // The folder may be on a slow disk: the file does not wait for it.
            let (send, receive) = channel();
            let file = first.clone();
            std::thread::spawn(move || send.send(beside(&file)));
            self.looking.replace(Some(receive));
        }
        self.play(&first, false);
    }

    pub fn add_to_list(&self, given: Vec<String>) {
        let files = unfold(&given);
        if self.list.borrow().items.is_empty() {
            return self.open(files);
        }
        self.list.borrow_mut().add(&files);
        self.show_list();
    }

    /// `by_itself`: nobody asked for this one, the last one was at its end.
    fn play(&self, file: &str, by_itself: bool) {
        if !self.has_to_wait(file, by_itself) {
            self.play_now(file, by_itself);
        }
    }

    pub fn play_now(&self, file: &str, by_itself: bool) {
        if !by_itself {
            self.failed.set(0);
        }
        self.by_itself.set(by_itself);
        if let Some(folder) = Path::new(file).parent().filter(|_| !file.contains("://")) {
            self.folder.replace(Some(folder.to_path_buf()));
        }
        if !self.private.get() {
            self.recent.borrow_mut().add(file);
        }
        self.begin_watching(file, by_itself);
        self.prepare_address(file);
        self.player.open(file);
        self.show_list();
        self.show_recent();
    }

    pub fn play_item(&self, id: &str) {
        let file = id.parse().ok().and_then(|id| self.list.borrow_mut().choose(id));
        if let Some(file) = file {
            self.play(&file, false);
        }
    }

    pub fn go_next(&self, by_itself: bool) {
        let next = self.list.borrow_mut().next();
        if let Some(file) = next {
            self.play(&file, by_itself);
        }
    }

    pub fn go_previous(&self) {
        let previous = self.list.borrow_mut().previous();
        if let Some(file) = previous {
            self.play(&file, false);
        }
    }

    /// The last picture or tone was played. A film stays there, music goes on. (The owner, 2026-12-26.)
    pub fn at_end(&self, music: bool) {
        match self.list.borrow().repeat {
            Repeat::One => return self.player.again(),
            Repeat::Off if !music => return,
            _ => {}
        }
        self.go_next(true);
    }

    /// One that nobody asked for cannot be played: the next one, but not round and round when none of them can.
    pub fn at_failure(&self) {
        self.failed.set(self.failed.get() + 1);
        if let Some(file) = self.player.last().filter(|_| !self.by_itself.get()) {
            self.offer_for_page(&file);
        }
        if self.by_itself.get() && self.failed.get() < self.list.borrow().items.len() {
            self.go_next(true);
        }
    }

    /// The rest of the folder, when it has been found.
    pub fn look_for_folder(&self) {
        let found = self.looking.borrow().as_ref().and_then(|looking| looking.try_recv().ok());
        if let Some(files) = found {
            self.looking.take();
            self.list.borrow_mut().surround(&files);
            self.show_list();
        }
    }

    pub fn remove_item(&self, id: &str) {
        let Ok(id) = id.parse() else { return };
        let before = self.list.borrow().clone();
        let Some(file) = before.items.iter().find(|item| item.id == id).map(|item| name(&item.file)) else {
            return;
        };
        self.list.borrow_mut().remove(id);
        self.offer_list_back(before, |words| words.invoke_taken_out(file.into()));
    }

    pub fn move_item(&self, id: &str, place: i32) {
        if let Ok(id) = id.parse() {
            self.list.borrow_mut().move_to(id, place.max(0) as usize);
            self.show_list();
        }
    }

    pub fn clear_list(&self) {
        let before = self.list.borrow().clone();
        self.list.borrow_mut().clear();
        self.offer_list_back(before, |words| words.invoke_list_emptied());
    }

    /// Something was taken out of the list: the message has "Undo" on it.
    fn offer_list_back(&self, before: Playlist, text: impl FnOnce(&Words) -> SharedString) {
        self.show_list();
        let now = self.list.borrow().ids();
        self.list_before.replace(Some((before, now)));
        if let Some(window) = self.window.upgrade() {
            let words = window.global::<Words>();
            window.invoke_tell(text(&words), 0, words.invoke_undo());
        }
    }

    /// "Undo". (Not when the list has changed since.)
    pub fn take_list_back(&self) {
        let Some((before, after)) = self.list_before.take() else { return };
        if self.list.borrow().ids() == after {
            self.list.replace(before);
            self.show_list();
        }
    }

    pub fn toggle_shuffle(&self) {
        let on = !self.list.borrow().is_shuffled();
        self.list.borrow_mut().set_shuffled(on);
        self.settings.borrow_mut().shuffle = on;
        self.show_list();
    }

    /// Off, all, one, off ...
    pub fn next_repeat(&self) {
        let repeat = match self.list.borrow().repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        self.list.borrow_mut().repeat = repeat;
        self.settings.borrow_mut().repeat = repeat;
        self.show_list();
    }

    /// The bar with the list and the buttons that depend on it.
    pub fn show_list(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let list = self.list.borrow();
        // (The one that is played may have been taken out: then none of them is it.)
        let played = self.player.last();
        let now = list.now().filter(|item| Some(&item.file) == played.as_ref()).map(|item| item.id);
        let wanted = window.get_list_search().to_lowercase();
        let items = list.items.iter().map(|item| (item, name(&item.file)));
        let entries = items.filter(|(_, name)| wanted.is_empty() || name.to_lowercase().contains(&wanted));
        let entry = |(item, name): (&crate::playlist::Item, String)| Entry {
            name: name.into(),
            id: item.id.to_string().into(),
            chosen: Some(item.id) == now,
        };
        window.set_list(ModelRc::new(VecModel::from(entries.map(entry).collect::<Vec<_>>())));
        window.set_list_count(list.items.len() as i32);
        window.set_can_next(list.has_next());
        window.set_can_previous(list.has_previous());
        window.set_shuffled(list.is_shuffled());
        window.set_repeat(list.repeat as i32);
    }

    pub fn show_recent(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let recent = self.recent.borrow();
        let entry =
            |file: &String| Entry { name: name(file).into(), id: file.as_str().into(), chosen: false };
        let entries: Vec<Entry> = recent.files.iter().take(IN_MENU).map(entry).collect();
        window.set_recent(ModelRc::new(VecModel::from(entries)));
    }

    pub fn clear_recent(&self) {
        self.recent.borrow_mut().clear();
        self.show_recent();
    }

    pub fn dialog(&self) -> rfd::AsyncFileDialog {
        match &*self.folder.borrow() {
            Some(folder) => rfd::AsyncFileDialog::new().set_directory(folder),
            None => rfd::AsyncFileDialog::new(),
        }
    }

    /// Asks for files to open, or to add to the list.
    pub fn ask_for_files(self: &Rc<App>, window: &MainWindow, add: bool) {
        let words = window.global::<Words>();
        let endings = [&VIDEOS[..], &SOUND, &crate::files::LISTS].concat();
        let dialog = self
            .dialog()
            .add_filter(words.invoke_videos(), &endings)
            .add_filter(words.invoke_all_files(), &["*"]);
        let app = self.clone();
        super::later(async move {
            let files = dialog.pick_files().await.unwrap_or_default();
            let files = texts(files.iter().map(|file| file.path().to_path_buf()));
            if add {
                app.add_to_list(files);
            } else {
                app.open(files);
            }
        });
    }

    pub fn ask_for_folder(self: &Rc<App>) {
        let (dialog, app) = (self.dialog(), self.clone());
        super::later(async move {
            if let Some(folder) = dialog.pick_folder().await {
                app.open(texts([folder.path().to_path_buf()]));
            }
        });
    }

    pub fn ask_where_to_save(self: &Rc<App>) {
        let (dialog, app) =
            (self.dialog().add_filter("M3U", &["m3u8"]).set_file_name("list.m3u8"), self.clone());
        super::later(async move {
            let Some(target) = dialog.save_file().await else { return };
            let files = app.list.borrow().files();
            if let Err(err) = write_list(target.path(), &files) {
                if let Some(window) = app.window.upgrade() {
                    window.invoke_tell(
                        window.global::<Words>().invoke_not_saved(err.to_string().into()),
                        2,
                        "".into(),
                    );
                }
            }
        });
    }
}

pub fn texts(files: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
    files.into_iter().map(|file| file.to_string_lossy().into_owned()).collect()
}
