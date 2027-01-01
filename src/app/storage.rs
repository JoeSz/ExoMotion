//! The page "Storage": where the settings and the data lie. The page itself is that of all Exo programs (exocommon).
use super::{options::language, App};
use crate::settings;
use crate::{MainWindow, SettingsTexts};
use exocommon::storage::{told, Pressed, Told};
use exocommon::{words, Value};
use std::rc::Rc;

impl App {
    pub fn list_storage(&self, all: &mut exocommon::Settings, icon: Option<String>, t: &SettingsTexts) {
        let (Some(storage), Some(options)) = (settings::storage(), &*self.options.borrow()) else { return };
        let tongue = all.language;
        let mut page = all.common("storage");
        if let Some(icon) = icon {
            page = page.icon(&icon);
        }
        options.storage.borrow().list(page, tongue, &storage, [&t.storage_settings, &t.storage_data]);
    }

    /// `true`: it was for this page.
    pub fn change_storage(&self, key: &str, value: &Value) -> bool {
        let changed = match (&*self.options.borrow(), settings::storage()) {
            (Some(options), Some(storage)) => options.storage.borrow_mut().changed(key, value, &storage),
            _ => false,
        };
        if changed {
            self.show_options();
        }
        changed
    }

    /// The button beside the field for a folder.
    pub fn browse_storage(self: &Rc<App>, key: &str) {
        let kind = self.options.borrow().as_ref().and_then(|options| options.storage.borrow().browses(key));
        let Some(kind) = kind else { return };
        let app = self.clone();
        super::later(async move {
            let Some(folder) = rfd::AsyncFileDialog::new().pick_folder().await else { return };
            if let (Some(options), Some(storage)) = (&*app.options.borrow(), settings::storage()) {
                options.storage.borrow_mut().named(kind, &folder.path().to_string_lossy(), &storage);
            }
            app.show_options();
        });
    }

    pub fn press_storage(&self, key: &str, button: usize) -> bool {
        let pressed = match (&*self.options.borrow(), settings::storage()) {
            (Some(options), Some(mut storage)) => {
                options.storage.borrow_mut().pressed(key, button, &mut storage)
            }
            _ => Pressed::No,
        };
        match pressed {
            Pressed::No => return false,
            Pressed::Done => self.show_options(),
            // (The film that is open goes on there.)
            Pressed::Restart => self.end_for_again(self.player.state().file.into_iter().collect()),
        }
        true
    }

    /// What has happened with the places at this start. (A chosen folder that is not there comes first.)
    pub fn tell_storage(&self, window: &MainWindow) {
        let Some(storage) = settings::storage() else { return };
        let tongue = words::language(&language(window));
        let mut all: Vec<&Told> = storage.told.iter().collect();
        all.sort_by_key(|one| !matches!(one, Told::Away(..)));
        let text = all.iter().map(|one| told(one, tongue)).collect::<Vec<_>>().join("\n");
        let bad = all.iter().any(|one| matches!(one, Told::Away(..) | Told::Failed(..)));
        if !text.is_empty() {
            eprintln!("exomotion: {text}");
            window.invoke_tell(text.into(), if bad { 2 } else { 0 }, "".into());
        }
    }
}
