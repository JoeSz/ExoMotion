//! The buttons below the picture: which of them fit now, and their list in the settings.
use super::App;
use crate::toolbar::{self, Row};
use crate::{BarGroup, BarRow, MainWindow, SettingsWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

fn list_model(ids: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(ids.iter().map(SharedString::from).collect::<Vec<_>>()))
}

fn groups(groups: &[Vec<String>]) -> ModelRc<BarGroup> {
    let all: Vec<BarGroup> = groups.iter().map(|ids| BarGroup { ids: list_model(ids) }).collect();
    ModelRc::new(VecModel::from(all))
}

impl App {
    fn fit_icon_bar(&self, window: &MainWindow) {
        let settings = self.settings.borrow();
        if (window.get_show_menu(), window.get_show_icons()) != (settings.menu_bar, settings.icon_bar) {
            window.set_show_menu(settings.menu_bar);
            window.set_show_icons(settings.icon_bar);
        }
        let mut chosen = toolbar::chosen(&settings.icons, toolbar::ICON_BAR);
        // (Its plugin is switched off.)
        chosen.retain(|id| id != "find-subtitles" || window.get_can_find_subtitles());
        // (The first of the layouts: before and after the free space.)
        let places = toolbar::arrange(1, &chosen, window.get_icons_room());
        if *self.icon_places.borrow() != places {
            window.set_icons_left(groups(&places.left));
            window.set_icons_right(groups(&places.right));
            self.icon_places.replace(places);
        }
    }

    /// The menu bar or the icon bar comes or goes.
    pub fn toggle_bar(&self, window: &MainWindow, menu: bool) {
        {
            let mut settings = self.settings.borrow_mut();
            let bar = if menu { &mut settings.menu_bar } else { &mut settings.icon_bar };
            *bar = !*bar;
            settings.save();
        }
        self.fit_icon_bar(window);
        if let Some(options) = &*self.options.borrow() {
            options.set_show_menu(self.settings.borrow().menu_bar);
            options.set_show_icons(self.settings.borrow().icon_bar);
        }
    }

    /// Ten times a second: another width, other buttons, or the speed is told beside them.
    pub fn fit_bar(&self, window: &MainWindow) {
        let texts = if window.get_speed().is_empty() { 0.0 } else { 46.0 }
            + if window.get_saving().is_empty() { 0.0 } else { 170.0 };
        let layout = toolbar::layout(&self.settings.borrow().layout);
        if window.get_layout() != layout as i32 {
            window.set_layout(layout as i32);
        }
        self.fit_icon_bar(window);
        let room = window.get_bar_room() - texts;
        if layout > 0 {
            // (The times beside or between the buttons; the others have them beside the slider.)
            let times = match toolbar::LAYOUTS[layout] {
                "line" => 130.0,
                "capsules" => 150.0,
                "centre" => 188.0,
                _ => 0.0,
            };
            let places = toolbar::arrange(
                layout,
                &toolbar::chosen(&self.settings.borrow().bar, toolbar::CONTROLS),
                room - times,
            );
            if *self.places.borrow() != places {
                window.set_bar_left(groups(&places.left));
                window.set_bar_middle(list_model(&places.middle));
                window.set_bar_right(groups(&places.right));
                self.places.replace(places);
            }
            return;
        }
        let list = toolbar::fitting(&toolbar::chosen(&self.settings.borrow().bar, toolbar::CONTROLS), room);
        if *self.bar.borrow() != list {
            let model: Vec<SharedString> = list.iter().map(SharedString::from).collect();
            window.set_bar(ModelRc::new(VecModel::from(model)));
            self.bar.replace(list);
        }
    }

    pub fn fill_bar(&self, window: &SettingsWindow) {
        let settings = self.settings.borrow();
        let chosen = if window.get_bar_which() == 1 {
            toolbar::chosen(&settings.icons, toolbar::ICON_BAR)
        } else {
            toolbar::chosen(&settings.bar, toolbar::CONTROLS)
        };
        let rows = toolbar::rows(&chosen);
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
        if window.get_bar_which() == 1 {
            self.settings.borrow_mut().icons = toolbar::saved(&rows, toolbar::ICON_BAR);
        } else {
            self.settings.borrow_mut().bar = toolbar::saved(&rows, toolbar::CONTROLS);
        }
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
        window.on_bar_other(move || {
            if let Some(window) = weak.upgrade() {
                app.fill_bar(&window);
            }
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_bar_usual(move || {
            if let Some(window) = weak.upgrade() {
                if window.get_bar_which() == 1 {
                    app.settings.borrow_mut().icons.clear();
                } else {
                    app.settings.borrow_mut().bar.clear();
                }
                app.settings.borrow().save();
                app.fill_bar(&window);
            }
        });
    }
}
