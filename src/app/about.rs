//! Help → About: version, licence, a penguin at the cinema, the look for a newer version; and Help → User guide.
use super::plugins::open_address;
use super::{options, App};
use crate::integrate::{self, IntegrationState};
use crate::update::{self, Release, PROJECT};
use crate::AboutWindow;
use slint::{ComponentHandle, SharedString};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// joe's logo: one line, drawn like with a pen.
const LOGO: &str = include_str!("../../ui/icons/joeszalai.svg");
/// The film begins after the curtain and "3, 2, 1". (`leader` in ui/about.slint.)
const LEADER: Duration = Duration::from_millis(3600);
/// How long the pen needs.
const DRAWING: Duration = Duration::from_millis(3000);

/// `state` in ui/about.slint.
const LOOKING: i32 = 1;
const NEWEST: i32 = 2;
const NEWER: i32 = 3;
const WORKING: i32 = 4;
const READY: i32 = 5;
const FAILED: i32 = 6;
const BLOCKED: i32 = 7;
const NO_ANSWER: i32 = 8;

thread_local! {
    static WINDOW: RefCell<Option<AboutWindow>> = const { RefCell::new(None) };
    static PEN: slint::Timer = slint::Timer::default();
    /// The newer version that was found.
    static FOUND: RefCell<Option<Release>> = const { RefCell::new(None) };
}

impl App {
    pub fn show_guide(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let language = options::language(&window);
        let language = if ["hu", "de"].contains(&language.as_str()) { language.as_str() } else { "en" };
        open_address(&format!("{PROJECT}/blob/main/docs/guide/{language}.md"));
    }

    pub fn show_about(self: &Rc<App>) {
        if WINDOW.with_borrow(Option::is_none) {
            match AboutWindow::new() {
                Ok(window) => {
                    self.connect_about(&window);
                    WINDOW.set(Some(window));
                }
                Err(err) => return eprintln!("exomotion: about: {err}"),
            }
        }
        WINDOW.with_borrow(|window| {
            let Some(window) = window else { return };
            super::skins::dress_all_parts(window);
            window.invoke_begin();
            if let Err(err) = window.show() {
                eprintln!("exomotion: about: {err}");
            }
        });
    }

    fn connect_about(self: &Rc<App>, window: &AboutWindow) {
        window.set_version(update::VERSION.into());
        window.set_project(PROJECT.trim_start_matches("https://").into());
        if let Some(main) = self.window.upgrade() {
            window.set_app_icon(main.get_app_icon());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (weak, stops) = (window.as_weak(), stop.clone());
        let close = move || {
            stops.store(true, Ordering::Relaxed);
            PEN.with(slint::Timer::stop);
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        };
        let also = close.clone();
        window.window().on_close_requested(move || {
            also();
            slint::CloseRequestResponse::HideWindow
        });
        window.on_leave(close);
        let app = self.clone();
        window.on_guide(move || app.show_guide());
        let weak = window.as_weak();
        window.on_film_begins(move || {
            if let Some(window) = weak.upgrade() {
                draw_logo(&window);
            }
        });
        window.on_page(|| {
            let found = FOUND.with_borrow(|found| found.as_ref().map(|release| release.page.clone()));
            open_address(&found.unwrap_or_else(|| PROJECT.into()));
        });
        let weak = window.as_weak();
        window.on_look(move || {
            if let Some(window) = weak.upgrade() {
                look(&window);
            }
        });
        let (weak, app) = (window.as_weak(), self.clone());
        window.on_update(move || {
            if let Some(window) = weak.upgrade() {
                stop.store(false, Ordering::Relaxed);
                let icon = app.settings.borrow().icon_number();
                start_update(&window, stop.clone(), icon);
            }
        });
    }
}

/// The colours have changed.
pub fn dress() {
    WINDOW.with_borrow(|window| window.iter().for_each(super::skins::dress_all_parts));
}

/// The program ends.
pub fn end() {
    PEN.with(slint::Timer::stop);
    WINDOW.set(None);
}

/// Asks GitHub on a thread of its own.
fn look(window: &AboutWindow) {
    if window.get_state() == LOOKING || window.get_state() == WORKING {
        return;
    }
    window.set_state(LOOKING);
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let result = update::newer();
        let _ = weak.upgrade_in_event_loop(move |window| {
            let state = match &result {
                Ok(Some(_)) => NEWER,
                Ok(None) => NEWEST,
                Err(err) => {
                    window.set_problem(err.as_str().into());
                    NO_ANSWER
                }
            };
            let release = result.ok().flatten();
            if let Some(release) = &release {
                window.set_newer(release.version.as_str().into());
                let size = release.file.as_ref().map_or(0, |file| file.size.div_ceil(1_000_000));
                window.set_size(size as i32);
                let folder = integrate::program_file().parent().map(|folder| folder.display().to_string());
                window.set_folder(folder.unwrap_or_default().into());
            }
            FOUND.set(release);
            window.set_state(state);
        });
    });
}

/// Loads the newer version and puts it in the place of this one, on a thread of its own.
fn start_update(window: &AboutWindow, stop: Arc<AtomicBool>, icon: usize) {
    let Some(Release { version, file: Some(file), .. }) = FOUND.with_borrow(Clone::clone) else { return };
    window.set_state(WORKING);
    window.set_done(0.0);
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let last = Cell::new(-2);
        let report = |share: f32| {
            let percent = if share < 0.0 { -1 } else { (share * 100.0) as i32 };
            if last.replace(percent) != percent {
                let _ = weak.upgrade_in_event_loop(move |window| window.set_done(share));
            }
        };
        let own = integrate::program_file();
        let in_menu = integrate::available() && integrate::state(&own) == IntegrationState::Installed;
        let result = update::install(&own, &file, &version, &report, &stop);
        if let Ok(new) = result.as_ref().map(|new| new.as_path()) {
            // The menu of the desktop goes on finding it under its new name.
            if in_menu && new != own {
                if let Err(err) = integrate::install(new, icon) {
                    eprintln!("exomotion: menu: {err}");
                }
            }
        }
        let _ = weak.upgrade_in_event_loop(move |window| {
            window.set_state(match result {
                Ok(_) => READY,
                // (The user has closed the window.)
                Err(reason) if reason.is_empty() => NEWER,
                Err(reason) if reason == update::DOES_NOT_START => BLOCKED,
                Err(reason) => {
                    window.set_problem(reason.into());
                    FAILED
                }
            });
        });
    });
}

/// The line grows from its start to its end, once the film has begun.
fn draw_logo(window: &AboutWindow) {
    let line = logo_line(LOGO);
    let begins = Instant::now() + LEADER;
    let weak = window.as_weak();
    window.set_logo(SharedString::default());
    PEN.with(|pen| {
        pen.start(slint::TimerMode::Repeated, Duration::from_millis(33), move || {
            let part = begins.elapsed().as_secs_f64() / DRAWING.as_secs_f64();
            let part = part.min(1.0);
            if let Some(window) = weak.upgrade() {
                // Slow at both ends, as a hand does it.
                window.set_logo(drawn(&line, part * part * (3.0 - 2.0 * part)).into());
            }
            if part >= 1.0 {
                PEN.with(slint::Timer::stop);
            }
        });
    });
}

/// The points along the path of the logo ("M x,y C x1,y1 x2,y2 x,y …").
fn logo_line(svg: &str) -> Vec<(f64, f64)> {
    let path = svg.split(" d=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default();
    let numbers: Vec<f64> = path
        .split(|letter: char| !(letter.is_ascii_digit() || letter == '.' || letter == '-'))
        .filter_map(|number| number.parse().ok())
        .collect();
    let (points, _) = numbers.as_chunks::<2>();
    let Some((start, curves)) = points.split_first() else { return Vec::new() };
    let mut line = vec![(start[0], start[1])];
    let mut from = *start;
    for [a, b, to] in curves.as_chunks::<3>().0 {
        for step in 1..=24 {
            let t = f64::from(step) / 24.0;
            let u = 1.0 - t;
            let at = |i: usize| {
                u * u * u * from[i] + 3.0 * u * u * t * a[i] + 3.0 * u * t * t * b[i] + t * t * t * to[i]
            };
            line.push((at(0), at(1)));
        }
        from = *to;
    }
    line
}

/// The first `part` (0..1) of the line, measured along it, as commands for a path.
fn drawn(line: &[(f64, f64)], part: f64) -> String {
    let length = |pair: &[(f64, f64)]| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
    let mut left = line.windows(2).map(length).sum::<f64>() * part;
    let Some(first) = line.first().filter(|_| part > 0.0) else { return String::new() };
    let mut commands = format!("M {:.1} {:.1}", first.0, first.1);
    for pair in line.windows(2) {
        let long = length(pair);
        if left <= 0.0 {
            break;
        }
        let share = if long > left { left / long } else { 1.0 };
        let (x, y) =
            (pair[0].0 + (pair[1].0 - pair[0].0) * share, pair[0].1 + (pair[1].1 - pair[0].1) * share);
        commands += &format!(" L {x:.1} {y:.1}");
        left -= long;
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_grows_to_its_end() {
        let line = logo_line(LOGO);
        assert_eq!((line.first(), line.last()), (Some(&(-180.0, 139.25)), Some(&(169.25, 254.75))));
        assert!(line.len() > 400);
        assert!(drawn(&line, 0.4).len() < drawn(&line, 0.6).len());
        assert!(drawn(&line, 1.0).ends_with(" 254.8"));
        assert!(drawn(&line, 0.0).is_empty() && logo_line("").is_empty() && drawn(&[], 1.0).is_empty());
    }
}
