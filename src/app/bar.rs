//! The buttons below the picture: which of them fit now.
use super::App;
use crate::toolbar;
use crate::{BarGroup, MainWindow};
use slint::{ModelRc, SharedString, VecModel};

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
        self.tell_options();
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
}
