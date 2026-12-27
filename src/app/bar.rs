//! The buttons below the picture: which of them fit now, and their list in the settings.
use super::App;
use crate::toolbar::{self, Row};
use crate::{BarRow, MainWindow, SettingsWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

impl App {
    /// Ten times a second: another width, other buttons, or the speed is told beside them.
    pub fn fit_bar(&self, window: &MainWindow) {
        let texts = if window.get_speed().is_empty() { 0.0 } else { 46.0 }
            + if window.get_saving().is_empty() { 0.0 } else { 170.0 };
        let room = window.get_bar_room() - texts;
        let list = toolbar::fitting(&toolbar::chosen(&self.settings.borrow().bar), room);
        if *self.bar.borrow() != list {
            let model: Vec<SharedString> = list.iter().map(SharedString::from).collect();
            window.set_bar(ModelRc::new(VecModel::from(model)));
            self.bar.replace(list);
        }
    }

    pub fn fill_bar(&self, window: &SettingsWindow) {
        let rows = toolbar::rows(&toolbar::chosen(&self.settings.borrow().bar));
        let rows: Vec<BarRow> =
            rows.into_iter().map(|row| BarRow { id: row.id.into(), shown: row.shown }).collect();
        window.set_bar_rows(ModelRc::new(VecModel::from(rows)));
    }

    /// The list is changed in its model, so that the row under the mouse is not made anew while it is dragged.
    fn change_bar(&self, window: &SettingsWindow, change: impl FnOnce(&VecModel<BarRow>)) {
        let model = window.get_bar_rows();
        let Some(rows) = model.as_any().downcast_ref::<VecModel<BarRow>>() else { return };
        change(rows);
        let rows: Vec<Row> = rows.iter().map(|row| Row { id: row.id.into(), shown: row.shown }).collect();
        self.settings.borrow_mut().bar = toolbar::saved(&rows);
        self.settings.borrow().save();
        if let Some(main) = self.window.upgrade() {
            self.fit_bar(&main);
        }
    }

    pub fn connect_bar(self: &Rc<App>, window: &SettingsWindow) {
        let change = |change: fn(&VecModel<BarRow>, usize, usize)| {
            let (app, weak) = (self.clone(), window.as_weak());
            move |at: i32, to: i32| {
                let (Some(window), Ok(at), Ok(to)) =
                    (weak.upgrade(), usize::try_from(at), usize::try_from(to))
                else {
                    return;
                };
                app.change_bar(&window, |rows| {
                    if at < rows.row_count() {
                        change(rows, at, to);
                    }
                });
            }
        };
        let show = change(|rows, at, on| {
            if let Some(row) = rows.row_data(at) {
                rows.set_row_data(at, BarRow { shown: on == 1, ..row });
            }
        });
        window.on_bar_show(move |at, on| show(at, i32::from(on)));
        window.on_bar_move(change(|rows, at, to| {
            // (One place after the other: each row only gets another content.)
            let mut at = at;
            while at != to.min(rows.row_count() - 1) {
                let next = if at < to { at + 1 } else { at - 1 };
                rows.swap(at, next);
                at = next;
            }
        }));
        let line =
            change(|rows, at, _| rows.insert(at + 1, BarRow { id: toolbar::LINE.into(), shown: true }));
        window.on_bar_line(move |at| line(at, 0));
        let remove = change(|rows, at, _| {
            if rows.row_data(at).is_some_and(|row| row.id == toolbar::LINE) {
                rows.remove(at);
            }
        });
        window.on_bar_remove(move |at| remove(at, 0));
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_bar_usual(move || {
            if let Some(window) = weak.upgrade() {
                app.settings.borrow_mut().bar.clear();
                app.settings.borrow().save();
                app.fill_bar(&window);
            }
        });
    }
}
