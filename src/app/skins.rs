//! The chosen skin on all windows, and its page in the settings. What a skin is: src/skin.rs (the same file as in ExoImageViewer), docs/skins.md.
use super::App;
use crate::picture;
use crate::settings::Settings;
use crate::skin::{Colors, Problem, Rgb, Skin};
use crate::{Icons, MainWindow, SettingsWindow, SkinColors, SkinRow, Theme};
use slint::{Color, ComponentHandle, Global, Image, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// The names of the icons that a skin can bring, in the order of `Icons` in ui/theme.slint.
const ICONS: [&str; 31] = [
    "audio-volume-high",
    "audio-volume-muted",
    "audio-x-generic",
    "document-open",
    "document-save",
    "list-add",
    "media-playback-pause",
    "media-playback-start",
    "media-playback-stop",
    "media-playlist-repeat",
    "media-playlist-repeat-song",
    "media-playlist-shuffle",
    "media-seek-backward",
    "media-seek-forward",
    "media-skip-backward",
    "media-skip-forward",
    "only-picture",
    "pencil",
    "view-fullscreen",
    "view-media-playlist",
    "view-refresh",
    "window-close",
    "color-picker",
    "draw-text",
    "edit-find",
    "media-record",
    "screenshot-all-monitors",
    "settings",
    "transform-crop",
    "show-menubar",
    "folder",
];

/// What the icon sets of Linux call them, where that is another name; the first one that is there is taken.
const ALSO: [(&str, &[&str]); 17] = [
    ("audio-volume-high", &["audio-volume-medium", "audio-volume"]),
    ("audio-x-generic", &["music"]),
    ("media-playlist-repeat", &["media-repeat-all"]),
    ("media-playlist-repeat-song", &["media-playlist-repeat-one", "media-repeat-single"]),
    ("media-playlist-shuffle", &["media-shuffle"]),
    ("only-picture", &["video-x-generic"]),
    ("pencil", &["edit-rename"]),
    ("view-media-playlist", &["view-list-details", "view-list"]),
    ("window-close", &["dialog-close"]),
    ("color-picker", &["color-select"]),
    ("draw-text", &["insert-text"]),
    ("edit-find", &["magnifier"]),
    ("screenshot-all-monitors", &["applets-screenshooter", "camera-photo"]),
    ("settings", &["settings-configure", "configure", "preferences-system"]),
    ("transform-crop", &["image-crop"]),
    ("show-menubar", &["application-menu", "show-menu", "open-menu"]),
    ("folder", &["folder-video", "folder-videos"]),
];

/// The icons in the small pictures of the list (`sample` in ui/theme.slint).
const SAMPLES: [&str; 4] = ["document-open", "media-playback-start", "audio-volume-high", "view-fullscreen"];

/// What the windows look like now; a window that is made later gets the same.
#[derive(Clone, Default)]
struct Dress {
    /// 0 as the system, 1 light, 2 dark.
    scheme: i32,
    colors: SkinColors,
    icons: ModelRc<Image>,
    /// The icons have colours of their own.
    colored: bool,
    /// What the skin lacks is not coloured either.
    one_colour: bool,
}

thread_local! {
    static DRESS: RefCell<Dress> = RefCell::default();
    /// The names of the skins in the list, "" = without.
    static LIST: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The colours are being changed: Qt then says that the system has changed.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// What has to be done when the system goes from light to dark, or back.
    static CHANGED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Where the user puts skins: beside the settings.
fn own_folder() -> Option<PathBuf> {
    Some(crate::settings::recent()?.with_file_name("skins"))
}

/// There, and beside the program.
fn folders() -> Vec<PathBuf> {
    own_folder().into_iter().chain(crate::plugins::beside_program("skins")).collect()
}

/// The skin and light or dark, first on the main window. The others: `App::dress_all`.
pub fn put_on(window: &MainWindow, settings: &Settings) {
    BUSY.set(true);
    let skin = crate::skin::open(&folders(), &settings.skin);
    let scheme =
        skin.as_ref().and_then(Skin::always_dark).map_or(settings.appearance, |dark| 1 + i32::from(dark));
    // Light or dark first: with "as the system" only then it is known which colours of the skin are the right ones.
    window.global::<Theme>().invoke_apply(if cfg!(target_os = "linux") { 0 } else { scheme });
    let dark = picture::set_colours(scheme).unwrap_or_else(|| window.global::<Theme>().get_is_dark());
    let colors = skin.as_ref().map(|skin| skin.colors(dark)).unwrap_or_default();
    let roles: Vec<[u32; 2]> =
        colors.qt_roles().into_iter().map(|(role, color)| [role, color.to_u32()]).collect();
    picture::add_colours(&roles, colors.disabled().map(Rgb::to_u32));
    let (icons, colored) = match &skin {
        Some(skin) => (icons(skin, &ICONS, ink(&colors, dark)), has_colors(skin, &ICONS)),
        None => (ModelRc::default(), false),
    };
    let one_colour = skin.as_ref().is_some_and(Skin::one_color);
    DRESS.set(Dress { scheme, colors: for_slint(&colors), icons, colored, one_colour });
    dress(window);
    BUSY.set(false);
}

/// Also for a window that is just being made.
pub fn dress<W>(window: &W)
where
    W: ComponentHandle,
    for<'a> Theme<'a>: Global<'a, W>,
    for<'a> Icons<'a>: Global<'a, W>,
{
    let dress = DRESS.with_borrow(Clone::clone);
    let theme = window.global::<Theme>();
    // (On Linux Qt has light and dark for all windows.)
    if !cfg!(target_os = "linux") {
        theme.invoke_apply(dress.scheme);
    }
    theme.set_skin(dress.colors);
    let icons = window.global::<Icons>();
    icons.set_colored(dress.colored);
    icons.set_one_colour(dress.one_colour);
    icons.set_skin(dress.icons);
}

extern "C" fn system_changed() {
    if BUSY.get() {
        return;
    }
    // (Not while Qt is telling it.)
    let _ = slint::invoke_from_event_loop(|| {
        CHANGED.with_borrow(|changed| {
            if let Some(changed) = changed {
                changed();
            }
        });
    });
}

impl App {
    /// All windows that are there, apart from the main one.
    pub fn dress_all(&self) {
        self.options.borrow().iter().for_each(dress);
        self.cutter.window.borrow().iter().for_each(dress);
        self.subtitle_search.window.borrow().iter().for_each(dress);
        self.dress_text_window();
        super::about::dress();
        #[cfg(windows)]
        self.recorder.window.borrow().iter().for_each(dress);
    }

    /// The settings have changed, or the files of the skin.
    fn dress_anew(&self) {
        let Some(main) = self.window.upgrade() else { return };
        put_on(&main, &self.settings.borrow());
        self.dress_all();
    }

    /// Once, when the program begins.
    pub fn watch_colours(self: &Rc<App>, window: &MainWindow) {
        let app = self.clone();
        window
            .on_canvas_changed(move |color| app.player.set_canvas(color.red(), color.green(), color.blue()));
        window.invoke_canvas_changed(window.get_canvas());
        let app = self.clone();
        CHANGED.set(Some(Box::new(move || {
            // (Without a skin the colours of the system come by themselves.)
            if !app.settings.borrow().skin.is_empty() {
                app.dress_anew();
            }
        })));
        picture::on_system_change(system_changed);
        window.on_system_colours_changed(|| {
            // (On Linux these are the colours that were set just now; there Qt tells it.)
            if !cfg!(target_os = "linux") {
                system_changed();
            }
        });
    }

    pub fn connect_skins(self: &Rc<App>, window: &SettingsWindow) {
        window.on_open_skin_folder(|| {
            let Some(folder) = own_folder() else { return };
            let _ = std::fs::create_dir_all(&folder);
            super::plugins::open_folder(&folder);
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_skin_chosen(move |number| {
            let id = LIST.with_borrow(|list| list.get(number.max(0) as usize).cloned());
            let (Some(window), Some(id)) = (weak.upgrade(), id) else { return };
            app.settings.borrow_mut().skin = id;
            app.settings.borrow().save();
            app.dress_anew();
            app.mark_chosen(&window);
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_look_for_skins(move || {
            if let Some(window) = weak.upgrade() {
                // (The files of the shown one may be others now, too.)
                app.dress_anew();
                app.fill_skins(&window);
            }
        });
    }

    pub fn fill_skins(&self, window: &SettingsWindow) {
        let Some(main) = self.window.upgrade() else { return };
        let dark = is_dark(main.global::<Theme>().get_background().color());
        let language = super::options::language(&main);
        let mut rows =
            vec![row(window.invoke_without_skin(), &Colors::default(), dark, ModelRc::default(), false)];
        let (mut ids, mut problems) = (vec![String::new()], Vec::<SharedString>::new());
        for found in crate::skin::find(&folders()) {
            match found.skin {
                Ok(skin) => {
                    let dark = skin.always_dark().unwrap_or(dark);
                    let colors = skin.colors(dark);
                    let samples = icons(&skin, &SAMPLES, ink(&colors, dark));
                    rows.push(row(
                        skin.name(&language).into(),
                        &colors,
                        dark,
                        samples,
                        has_colors(&skin, &SAMPLES),
                    ));
                    ids.push(found.id);
                }
                Err(problem) => {
                    let (too_new, why) = match problem {
                        Problem::TooNew => (true, String::new()),
                        Problem::Wrong(why) => (false, why),
                    };
                    problems.push(window.invoke_skin_problem(found.id.into(), too_new, why.into()));
                }
            }
        }
        window.set_skins(ModelRc::new(VecModel::from(rows)));
        window.set_skin_problems(ModelRc::new(VecModel::from(problems)));
        LIST.set(ids);
        window.set_skin_folder(own_folder().unwrap_or_default().display().to_string().into());
        self.mark_chosen(window);
    }

    fn mark_chosen(&self, window: &SettingsWindow) {
        let id = self.settings.borrow().skin.clone();
        // (One that is no longer there: as without.)
        let place = LIST.with_borrow(|list| list.iter().position(|other| *other == id)).unwrap_or(0);
        window.set_skin_index(place as i32);
        let always = crate::skin::open(&folders(), &id).and_then(|skin| skin.always_dark());
        window.set_skin_always(always.map_or(0, |dark| 1 + i32::from(dark)));
    }
}

fn color(rgb: Rgb) -> Color {
    let [r, g, b] = rgb.0;
    Color::from_rgb_u8(r, g, b)
}

fn is_dark(color: Color) -> bool {
    u32::from(color.red()) + u32::from(color.green()) + u32::from(color.blue()) < 384
}

fn for_slint(colors: &Colors) -> SkinColors {
    // (The usual colour of Slint is transparent: not in the skin.)
    let shown = |rgb: Option<Rgb>| rgb.map(color).unwrap_or_default();
    SkinColors {
        window: shown(colors.window),
        text: shown(colors.text),
        alternate: shown(colors.alternate()),
        button: shown(colors.button),
        accent: shown(colors.accent),
        accent_text: shown(colors.accent.map(Rgb::ink)),
        accent_ink: shown(colors.accent_ink()),
        border: shown(colors.border),
        canvas: shown(colors.canvas),
    }
}

/// About the usual colours, light and dark: for the small pictures and for icons in the colour of the text.
const USUAL: [[u32; 7]; 2] = [
    [0xeff0f1, 0x232629, 0xffffff, 0xfcfcfc, 0x3daee9, 0xb9bcbe, 0x000000],
    [0x202326, 0xfcfcfc, 0x141618, 0x292c30, 0x3daee9, 0x4c5257, 0x000000],
];

fn ink(colors: &Colors, dark: bool) -> Rgb {
    colors.text.unwrap_or(Rgb::from_u32(USUAL[usize::from(dark)][1]))
}

/// The name of an icon, and what else its file may be called.
fn names_of(name: &'static str) -> Vec<&'static str> {
    let also = ALSO.iter().find(|(own, _)| *own == name).map_or(&[] as &[&str], |(_, also)| also);
    std::iter::once(name).chain(also.iter().copied()).collect()
}

/// An empty image where the skin has none that can be used.
fn icons(skin: &Skin, names: &[&'static str], ink: Rgb) -> ModelRc<Image> {
    let load = |name: &&'static str| {
        let image = Image::load_from_svg_data(&skin.icon(&names_of(name), ink)?);
        if image.is_err() {
            eprintln!("exomotion: the icon {name} of the skin is damaged");
        }
        image.ok()
    };
    let images: Vec<Image> = names.iter().map(|name| load(name).unwrap_or_default()).collect();
    ModelRc::new(VecModel::from(images))
}

/// Not "one-color": then an icon is the same whatever the colour of the text is.
fn has_colors(skin: &Skin, names: &[&'static str]) -> bool {
    let icon = |name: &'static str, ink: u8| skin.icon(&names_of(name), Rgb([ink; 3]));
    names.iter().any(|name| icon(name, 0).is_some_and(|black| Some(black) == icon(name, 255)))
}

fn row(name: SharedString, colors: &Colors, dark: bool, icons: ModelRc<Image>, colored: bool) -> SkinRow {
    let usual = USUAL[usize::from(dark)].map(Rgb::from_u32);
    let or = |given: Option<Rgb>, place: usize| color(given.unwrap_or(usual[place]));
    SkinRow {
        name,
        window: or(colors.window, 0),
        text: or(colors.text, 1),
        field: or(colors.field, 2),
        button: or(colors.button, 3),
        accent: or(colors.accent, 4),
        border: or(colors.border, 5),
        canvas: or(colors.canvas, 6),
        icons,
        colored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The number of an icon in ui/theme.slint is its place in the list here, and the description for those who make skins has all of them.
    #[test]
    fn the_lists_of_icons_agree() {
        let (ui, about) = (include_str!("../../ui/theme.slint"), include_str!("../../docs/skins.md"));
        for (place, name) in ICONS.iter().enumerate() {
            let line =
                ui.lines().skip_while(|line| line.trim() != format!("// {name}")).nth(1).unwrap_or_default();
            assert!(line.contains(&format!("root.pick({place}, ")), "{place} {name}: {line}");
            let names = names_of(name).iter().map(|name| format!("`{name}`")).collect::<Vec<_>>();
            let line = about.lines().find(|line| line.starts_with(&format!("| {} |", names[0])));
            assert!(line.is_some_and(|line| names.iter().all(|name| line.contains(name))), "{name}");
        }
        assert_eq!(ui.matches("root.pick(").count(), ICONS.len());
        assert!(SAMPLES.iter().all(|name| ICONS.contains(name)));
        assert!(ALSO.iter().all(|(own, _)| ICONS.contains(own)));
        // One file is one icon.
        let mut all: Vec<&str> = ICONS.iter().flat_map(|name| names_of(name)).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    /// The skins that come with the program: all can be read, and so can everything that is written in their colours.
    #[test]
    fn our_own_skins_are_right() {
        let found = crate::skin::find(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("skins")]);
        assert_eq!(found.len(), 17);
        for found in found {
            let skin = found.skin.unwrap_or_else(|problem| panic!("{}: {problem:?}", found.id));
            // (Some names are the same in all languages.)
            assert!(
                ["en", "hu", "de"].iter().all(|language| !skin.name(language).trim().is_empty()),
                "{}",
                found.id
            );
            // All icons or none, and all of them can be drawn; the licence of pictures by others is with them.
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skins").join(&found.id);
            if folder.join("icons").is_dir() {
                assert!(folder.join("LICENSE.txt").is_file(), "{}", found.id);
                for name in ICONS {
                    let svg =
                        skin.icon(&[name], Rgb([255; 3])).unwrap_or_else(|| panic!("{} {name}", found.id));
                    assert!(Image::load_from_svg_data(&svg).is_ok(), "{} {name}", found.id);
                }
            }
            for dark in [false, true] {
                let colors = skin.colors(dark);
                for below in [colors.window, colors.field, colors.button, colors.canvas] {
                    let good = colors.text.zip(below).is_none_or(|(text, below)| text.contrast(below) >= 7.0);
                    assert!(good, "{}: {below:?}", found.id);
                }
            }
        }
    }
}
