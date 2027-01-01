//! The chosen skin on all windows, and its small picture in the settings. What a skin is: exocommon (the same for all Exo programs), docs/skins.md.
use super::App;
use crate::picture;
use crate::settings::Settings;
use crate::skin::{Colors, Rgb, Skin};
use crate::{Exo, ExoDress, ExoWords, Icons, MainWindow, SettingsTexts, SkinColors, Theme};
use exocommon::settings::Maker;
use exocommon::{CardSize, Looks, Plain, Sample};
use slint::{Color, ComponentHandle, Global, Image, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// The names of the icons that a skin can bring, in the order of `Icons` in ui/theme.slint.
const ICONS: [&str; 32] = [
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
    "view-restore",
];

/// The pages of the settings that only ExoMotion has, and their icons; a skin that has these names changes them. (The others: ui/icons of exocommon.)
const PAGES: [(&str, &str); 10] = [
    ("page-toolbar", include_str!("../../ui/icons/pages/page-toolbar.svg")),
    ("page-keys", include_str!("../../ui/icons/pages/page-keys.svg")),
    ("page-playback", include_str!("../../ui/icons/pages/page-playback.svg")),
    ("page-subtitles", include_str!("../../ui/icons/pages/page-subtitles.svg")),
    ("page-video", include_str!("../../ui/icons/pages/page-video.svg")),
    ("page-record", include_str!("../../ui/icons/pages/page-record.svg")),
    ("page-cut", include_str!("../../ui/icons/pages/page-cut.svg")),
    ("page-cast", include_str!("../../ui/icons/pages/page-cast.svg")),
    ("page-remote", include_str!("../../ui/icons/pages/page-remote.svg")),
    ("page-other", include_str!("../../ui/icons/pages/page-other.svg")),
];

/// `(name of the button, name of its icon in a skin, coloured, in the colour of the text)`: as in ui/bar.slint, for the list in the settings.
macro_rules! button_icons {
    ($($id:literal, $skin:literal, $file:literal;)*) => {
        const BUTTONS: &[(&str, &str, &str, &str)] = &[$((
            $id, $skin, include_str!(concat!("../../ui/icons/papirus/", $file, ".svg")), include_str!(concat!("../../ui/icons/", $file, ".svg")),
        )),*];
    };
}
button_icons! {
    "open", "document-open", "open";
    "address", "", "address";
    "open-folder", "folder", "folder";
    "back", "media-seek-backward", "back";
    "play", "media-playback-start", "play";
    "forward", "media-seek-forward", "forward";
    "stop", "media-playback-stop", "stop";
    "previous", "media-skip-backward", "previous";
    "next", "media-skip-forward", "next";
    "slower", "", "slower";
    "faster", "", "faster";
    "shuffle", "media-playlist-shuffle", "shuffle";
    "repeat", "media-playlist-repeat", "repeat";
    "volume", "audio-volume-high", "volume";
    "sound", "", "equalizer";
    "next-audio", "audio-x-generic", "music";
    "next-subtitle", "draw-text", "subtitle";
    "find-subtitles", "edit-find", "find";
    "picture", "color-picker", "look";
    "save-picture", "screenshot-all-monitors", "camera";
    "cut", "transform-crop", "cut";
    "convert", "", "convert";
    "record", "media-record", "record";
    "cast", "", "cast";
    "list", "view-media-playlist", "list";
    "information", "", "information";
    "only-video", "only-picture", "only-video";
    "full", "view-fullscreen", "full";
    "settings", "settings", "settings";
    "menu-bar", "show-menubar", "menu";
}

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

/// The icons in the small pictures of the skins, and ours for a skin that has none.
const SAMPLES: [(&str, &str); 4] = [
    ("document-open", include_str!("../../ui/icons/papirus/open.svg")),
    ("media-playback-start", include_str!("../../ui/icons/papirus/play.svg")),
    ("audio-volume-high", include_str!("../../ui/icons/papirus/volume.svg")),
    ("view-fullscreen", include_str!("../../ui/icons/papirus/full.svg")),
];

/// What the windows look like now; a window that is made later gets the same.
#[derive(Clone, Default)]
struct Dress {
    /// 0 as the system, 1 light, 2 dark.
    scheme: i32,
    /// How large the texts are.
    letters: i32,
    /// The look that is seen now is the dark one.
    dark: bool,
    /// There is no skin (or it is gone).
    without: bool,
    /// The two letters of the language of the windows.
    language: String,
    /// With those of the user; None: as the system has it.
    now: Colors,
    colors: SkinColors,
    icons: ModelRc<Image>,
    /// The icons have colours of their own.
    colored: bool,
    /// What the skin lacks is not coloured either.
    one_colour: bool,
}

thread_local! {
    static DRESS: RefCell<Dress> = RefCell::default();
    /// The system is dark, as far as it was seen.
    static SYSTEM: Cell<bool> = const { Cell::new(false) };
    /// Its colours, light and dark: about the usual ones, until they were seen.
    static OF_SYSTEM: RefCell<[Colors; 2]> = RefCell::new(USUAL.map(usual));
    /// The colours are being changed: Qt then says that the system has changed.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// What has to be done when the system goes from light to dark, or back.
    static CHANGED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Where the user puts skins: beside the settings.
fn own_folder() -> Option<PathBuf> {
    crate::settings::own("skins")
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
    if scheme == 0 {
        SYSTEM.set(dark);
    }
    let colors =
        settings.own_colors.get(&settings.skin).map_or(colors.clone(), |own| colors.with(own.of(dark)));
    let roles: Vec<[u32; 2]> =
        colors.qt_roles().into_iter().map(|(role, color)| [role, color.to_u32()]).collect();
    picture::add_colours(&roles, colors.disabled().map(Rgb::to_u32));
    // (The user can take the icons of another skin, and one that is gone counts as that of the skin.)
    let other = match settings.icons_of.as_str() {
        "" | Looks::OWN => None,
        id => crate::skin::open(&folders(), id),
    };
    let drawn = if settings.icons_of == Looks::OWN { None } else { other.as_ref().or(skin.as_ref()) };
    let (icons, colored) = match drawn {
        Some(skin) => (icons(skin, &ICONS, ink(&colors, dark)), has_colors(skin, &ICONS)),
        None => (ModelRc::default(), false),
    };
    let (one_colour, without) = (drawn.is_some_and(Skin::is_one_color), skin.is_none());
    let shown = for_slint(&colors);
    let language = super::options::language(window);
    let letters = settings.letters.clamp(*exocommon::LETTERS.start(), *exocommon::LETTERS.end());
    DRESS.set(Dress {
        scheme,
        letters,
        dark,
        without,
        language,
        now: colors,
        colors: shown,
        icons,
        colored,
        one_colour,
    });
    dress_all_parts(window);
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

/// Also for a window that has the controls of the settings (exocommon) in it.
pub fn dress_all_parts<W>(window: &W)
where
    W: ComponentHandle + ExoDress,
    for<'a> Theme<'a>: Global<'a, W>,
    for<'a> Icons<'a>: Global<'a, W>,
    for<'a> Exo<'a>: Global<'a, W>,
{
    dress(window);
    window.exo_dress(&now(), DRESS.with_borrow(|dress| dress.letters));
    let exo = window.global::<Exo>();
    // (The menu of a field; the others belong to the settings.)
    let (words, at) =
        (&exocommon::words::WORDS, DRESS.with_borrow(|dress| exocommon::words::language(&dress.language)));
    exo.set_words(ExoWords {
        cut: words.cut[at].into(),
        copy: words.copy[at].into(),
        paste: words.paste[at].into(),
        select_all: words.select_all[at].into(),
        ..ExoWords::default()
    });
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
        self.options.borrow().iter().for_each(|options| dress(&options.window));
        self.cutter.window.borrow().iter().for_each(dress_all_parts);
        self.dress_text_window();
        self.dress_media();
        super::about::dress();
        #[cfg(any(windows, target_os = "linux"))]
        self.recorder.window.borrow().iter().for_each(dress_all_parts);
    }

    /// The settings have changed, or the files of the skin.
    pub fn dress_anew(&self) {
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
            let settings = app.settings.borrow();
            let own =
                !(settings.skin.is_empty() && settings.own_colors.is_empty() && settings.icons_of.is_empty());
            drop(settings);
            if own {
                app.dress_anew();
            }
            app.fit_tray();
            app.show_options();
        })));
        picture::on_system_change(system_changed);
        window.on_system_colours_changed(|| {
            // (On Linux these are the colours that were set just now; there Qt tells it.)
            if !cfg!(target_os = "linux") {
                system_changed();
            }
        });
    }
}

/// Opens the folder where the user puts skins.
pub fn open_own_folder() {
    let Some(folder) = own_folder() else { return };
    let _ = std::fs::create_dir_all(&folder);
    super::plugins::open_folder(&folder);
}

pub fn system_is_dark() -> bool {
    SYSTEM.get()
}

/// What the windows are painted with now.
pub fn now() -> Colors {
    DRESS.with_borrow(|dress| dress.now.clone())
}

/// The skins for the page in the settings.
pub fn looks(main: &MainWindow, settings: &Settings, texts: &SettingsTexts) -> Looks {
    let mut looks = Looks::new(&folders(), vec![Plain::new("", &texts.without, None)]);
    looks.folder = own_folder();
    let ours = ["open-folder", "find-subtitles", "open", "settings"];
    looks.own_icons = ours.map(|id| button_icon(None, id).0).into();
    looks.picture = Some((CardSize { width: 120, height: 72, around: true }, card));
    fit(&mut looks, main, settings, texts);
    looks
}

/// As it is in the settings now, in the language of now.
pub fn fit(looks: &mut Looks, main: &MainWindow, settings: &Settings, texts: &SettingsTexts) {
    looks.scheme = settings.appearance.clamp(0, 2) as usize;
    looks.skin.clone_from(&settings.skin);
    looks.icons.clone_from(&settings.icons_of);
    looks.own.clone_from(&settings.own_colors);
    looks.canvas = Some(texts.canvas.to_string());
    looks.plain = vec![Plain::new("", &texts.without, Some(colours_of_system(main, settings)))];
}

/// What was chosen on that page.
pub fn keep(looks: &Looks, settings: &mut Settings) {
    settings.appearance = looks.scheme as i32;
    settings.skin.clone_from(&looks.skin);
    settings.icons_of.clone_from(&looks.icons);
    settings.own_colors.clone_from(&looks.own);
}

/// Without a skin the colours are those of the system, and each of them can be changed, too. Those of the user are not the system's: there the last one stays.
fn colours_of_system(main: &MainWindow, settings: &Settings) -> [Colors; 2] {
    let (dark, without) = DRESS.with_borrow(|dress| (dress.dark, dress.without));
    if without {
        let theme = main.global::<Theme>();
        let seen = |color: Color| Some(Rgb([color.red(), color.green(), color.blue()]));
        let now = Colors {
            window: seen(theme.get_background().color()),
            text: seen(theme.get_foreground().color()),
            // (It does not tell this one.)
            field: None,
            button: seen(theme.get_control_background().color()),
            accent: seen(theme.get_accent_background().color()),
            border: seen(theme.get_border().color()),
            canvas: seen(theme.get_canvas()),
        };
        let own = settings.own_colors.get(&settings.skin).map(|own| own.of(dark).all()).unwrap_or_default();
        OF_SYSTEM.with_borrow_mut(|both| {
            for (place, seen) in now.all().into_iter().enumerate().filter(|(place, _)| own[*place].is_none())
            {
                if let (Some(to), Some(_)) = (both[usize::from(dark)].place(place), seen) {
                    *to = seen;
                }
            }
        });
    }
    OF_SYSTEM.with_borrow(Clone::clone)
}

/// The program in the colours of a skin, small: the video, the list, the slider, four icons and a button.
fn card(sample: &Sample) -> String {
    let usual = USUAL[usize::from(sample.dark)].map(Rgb::from_u32);
    let all = sample.colors.all();
    let [window, text, field, button, accent, border, canvas]: [String; 7] =
        std::array::from_fn(|at| all[at].unwrap_or(usual[at]).text());
    let icons: String = SAMPLES
        .iter()
        .enumerate()
        .map(|(at, (name, ours))| sample.icon(&names_of(name), ours, 6 + at as i32 * 18, 56, 13))
        .collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 72"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7db7e8"/><stop offset=".55" stop-color="#cfe3ee"/><stop offset=".56" stop-color="#6d9a5b"/><stop offset="1" stop-color="#4d7a43"/></linearGradient></defs><rect x=".5" y=".5" width="119" height="71" rx="3" fill="{window}" stroke="{border}"/><rect x="1" y="1" width="76" height="46" fill="{canvas}"/><rect x="1" y="1" width="76" height="32" fill="url(#s)"/><rect x="77" y="1" width="42" height="46" fill="{field}"/><rect x="77" y="5" width="42" height="9" fill="{accent}"/><rect x="81" y="20" width="32" height="2" fill="{text}"/><rect x="81" y="28" width="22" height="2" fill="{text}"/><rect x="6" y="50" width="108" height="3" rx="1.5" fill="{border}"/><rect x="6" y="50" width="44" height="3" rx="1.5" fill="{accent}"/>{icons}<rect x="88.5" y="57.5" width="25" height="10" rx="2" fill="{button}" stroke="{border}"/></svg>"##
    )
}

/// The SVG of an icon of the skin whose icons are used (`Looks::icons_from`).
fn of_skin(skin: Option<&Skin>, name: &'static str) -> Option<String> {
    let (colors, dark) = DRESS.with_borrow(|dress| (dress.now.clone(), dress.dark));
    String::from_utf8(skin?.icon(&names_of(name), ink(&colors, dark))?).ok()
}

/// The icon of one of `PAGES`.
pub fn page_icon(skin: Option<&Skin>, name: &str) -> String {
    let (name, ours) = PAGES.iter().find(|(own, _)| *own == name).unwrap_or(&PAGES[PAGES.len() - 1]);
    of_skin(skin, name).unwrap_or_else(|| (*ours).into())
}

/// The icon of the skin for a page that all Exo programs have, if it brings one of this name.
pub fn own_icon(skin: Option<&Skin>, name: &'static str) -> Option<String> {
    of_skin(skin, name)
}

/// A page that all Exo programs have, with the icon of the skin, if it brings one of this name.
pub fn with_icon<'a>(page: Maker<'a>, skin: Option<&Skin>, name: &'static str) -> Maker<'a> {
    match of_skin(skin, name) {
        Some(icon) => page.icon(&icon),
        None => page,
    }
}

/// The icon of the page of a plugin.
pub fn plugin_icon(skin: Option<&Skin>, plugin: &str) -> String {
    let name = match plugin {
        "recorder" => "page-record",
        "cutter" => "page-cut",
        "cast" => "page-cast",
        "remote" => "page-remote",
        _ => "page-other",
    };
    page_icon(skin, name)
}

/// The icon of a button of the bars, and whether it has colours of its own: as `Bar.icon` in ui/bar.slint. (The free space has none.)
pub fn button_icon(skin: Option<&Skin>, id: &str) -> (String, bool) {
    let Some((_, name, coloured, plain)) = BUTTONS.iter().find(|(own, ..)| *own == id) else {
        return (String::new(), false);
    };
    if let Some(icon) = of_skin(skin, name).filter(|_| !name.is_empty()) {
        return (icon, DRESS.with_borrow(|dress| dress.colored));
    }
    if skin.is_some_and(Skin::is_one_color) {
        ((*plain).into(), false)
    } else {
        ((*coloured).into(), true)
    }
}

fn color(rgb: Rgb) -> Color {
    let [r, g, b] = rgb.0;
    Color::from_rgb_u8(r, g, b)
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

fn usual(all: [u32; 7]) -> Colors {
    let [window, text, field, button, accent, border, canvas] = all.map(|one| Some(Rgb::from_u32(one)));
    Colors { window, text, field, button, accent, border, canvas }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbar;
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
        assert!(SAMPLES.iter().all(|(name, _)| ICONS.contains(name)));
        assert!(ALSO.iter().all(|(own, _)| ICONS.contains(own)));
        // One file is one icon.
        let mut all: Vec<&str> = ICONS.iter().flat_map(|name| names_of(name)).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    /// The icons in the list of the buttons are those that ui/bar.slint shows.
    #[test]
    fn every_button_has_its_icon() {
        let ui = include_str!("../../ui/theme.slint");
        for id in toolbar::ALL.into_iter().filter(|id| *id != toolbar::GAP) {
            let (icon, coloured) = button_icon(None, id);
            assert!(coloured && Image::load_from_svg_data(icon.as_bytes()).is_ok(), "{id}");
        }
        for (id, name, ..) in BUTTONS.iter().filter(|(_, name, ..)| !name.is_empty()) {
            assert!(toolbar::ALL.contains(id) && ICONS.contains(name), "{id}");
            assert!(ui.contains(&format!("// {name}\n")), "{name}");
        }
        assert_eq!(button_icon(None, toolbar::GAP), (String::new(), false));
        assert!(
            plugin_icon(None, "recorder").contains("<svg") && page_icon(None, "nothing").contains("<svg")
        );
    }

    #[test]
    fn the_small_picture_of_a_skin() {
        for dark in [false, true] {
            let colors = Colors { accent: Rgb::typed("#c58be6"), ..usual(USUAL[usize::from(dark)]) };
            let picture = card(&Sample { skin: None, colors, dark });
            assert!(picture.contains("#c58be6"));
            assert!(
                Image::load_from_svg_data(picture.as_bytes()).is_ok_and(|image| image.size().width == 120)
            );
        }
    }

    /// The skins that come with the program: all can be read, and so can everything that is written in their colours.
    #[test]
    fn our_own_skins_are_right() {
        let found = crate::skin::find(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../exocommon/skins")]);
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
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../exocommon/skins").join(&found.id);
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
