//! Subtitles from the internet (plugins/subtitles): the window that looks for them. Nothing goes to the internet before it is opened.
use super::App;
use crate::plugins::{Worker, SUBTITLES};
use crate::talk_subtitles::{Answer, Order, Subtitle, Why};
use crate::tracks::{language, Kind};
use crate::{AppIcons, FoundSubtitle, SubtitleWindow, Words};
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

const SERVICE: &str = "https://www.opensubtitles.com";

#[derive(Default)]
pub struct SubtitleSearch {
    worker: RefCell<Option<Worker<Answer>>>,
    pub window: RefCell<Option<SubtitleWindow>>,
    /// The film for which was searched.
    film: RefCell<String>,
    found: RefCell<Vec<Subtitle>>,
}

/// Behind these the name of a file is no longer the name of the film.
const TAGS: [&str; 44] = [
    "480p", "576p", "720p", "1080p", "1080i", "2160p", "4k", "uhd", "bluray", "blu-ray", "bdrip", "brrip",
    "webrip", "web-dl", "webdl", "web", "hdtv", "hdrip", "dvdrip", "dvd", "x264", "x265", "h264", "h265",
    "hevc", "avc", "av1", "xvid", "divx", "remux", "hdr", "hdr10", "dv", "10bit", "8bit", "proper", "repack",
    "unrated", "aac", "ac3", "dts", "ddp5", "hun", "multi",
];

/// "The.Film.1999.1080p.BluRay.x264-ABC.mkv" → "The Film 1999"; "Series.S02E05.720p.mkv" → "Series S02E05"
pub fn words_of(name: &str) -> String {
    let name = Path::new(name).file_stem().unwrap_or_default().to_string_lossy();
    let (mut clean, mut depth) = (String::new(), 0_u32);
    for letter in name.chars() {
        match letter {
            // (What stands in these brackets is about the file.)
            '[' | '{' => depth += 1,
            ']' | '}' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            '.' | '_' | '+' | '(' | ')' => clean.push(' '),
            _ => clean.push(letter),
        }
    }
    let mut words = Vec::new();
    for word in clean.split_whitespace().filter(|word| *word != "-") {
        let small = word.to_lowercase();
        let first = small.split('-').next().unwrap_or_default();
        if !words.is_empty() && (TAGS.contains(&small.as_str()) || TAGS.contains(&first)) {
            break;
        }
        words.push(word);
        let is_year = small.len() == 4 && small.parse::<u32>().is_ok_and(|year| (1900..2100).contains(&year));
        let is_episode = small.starts_with('s')
            && small.split_once('e').is_some_and(|(season, episode)| {
                let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
                digits(&season[1..]) && digits(episode)
            });
        if words.len() > 1 && (is_year || is_episode) {
            break;
        }
    }
    words.join(" ")
}

/// "hu, en de" → hu, en, de. (Some languages of the service have a country: pt-br.)
pub fn codes(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for word in text.to_lowercase().split([',', ';', ' ']) {
        let good = (2..=5).contains(&word.len())
            && word.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
        if good && !all.iter().any(|one| one == word) {
            all.push(word.to_string());
        }
    }
    all
}

/// "https://www.a.eu/x?s={}" → a.eu, and the address with these words. `None`: that is no address of a website.
pub fn site(pattern: &str, words: &str) -> Option<(String, String)> {
    let rest = pattern.strip_prefix("https://").or_else(|| pattern.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.trim_start_matches("www.");
    if !host.contains('.')
        || pattern.contains(|letter: char| letter.is_whitespace() || letter.is_control() || letter == '"')
    {
        return None;
    }
    let mut safe = String::new();
    for byte in words.trim().bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => safe.push(byte as char),
            _ => safe += &format!("%{byte:02X}"),
        }
    }
    Some((host.into(), pattern.replace("{}", &safe)))
}

/// The service counts anew at midnight (UTC).
fn hours_left() -> i32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs());
    (24 - now / 3600 % 24) as i32
}

/// "12345" → "12 345"
fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push('\u{202f}');
        }
        text.push(digit);
    }
    text
}

impl App {
    pub fn show_subtitle_search(self: &Rc<App>) {
        let state = self.player.state();
        let (Some(file), true) = (state.file.clone(), self.plugin(SUBTITLES).is_some()) else { return };
        if self.subtitle_search.window.borrow().is_none() {
            match SubtitleWindow::new() {
                Ok(window) => {
                    self.connect_subtitle_search(&window);
                    self.subtitle_search.window.replace(Some(window));
                }
                Err(err) => return eprintln!("exomotion: subtitles: {err}"),
            }
        }
        let search = &self.subtitle_search;
        let borrowed = search.window.borrow();
        let Some(window) = &*borrowed else { return };
        super::skins::dress(window);
        window
            .set_app_icon(window.global::<AppIcons>().invoke_at(self.settings.borrow().icon_number() as i32));
        let place = site(&self.settings.borrow().subtitle_site, "");
        window.set_site(place.map(|(name, _)| name).unwrap_or_default().into());
        let other = *search.film.borrow() != file;
        if other {
            let of_file = words_of(&crate::player::name(&file));
            window.set_words(if of_file.is_empty() { state.title() } else { of_file }.into());
            window.set_languages(self.subtitle_languages().join(", ").into());
            window.set_for_file(Path::new(&file).is_file());
            search.film.replace(file);
        }
        let _ = window.show();
        window.invoke_focus_words();
        if other && !window.get_busy() {
            self.search_subtitles(window, true);
        }
    }

    /// Those of the settings, or the language of the window and English.
    fn subtitle_languages(&self) -> Vec<String> {
        let chosen = codes(&self.settings.borrow().subtitle_languages.join(","));
        if !chosen.is_empty() {
            return chosen;
        }
        let own = self.window.upgrade().map(|window| super::options::language(&window)).unwrap_or_default();
        codes(&format!("{own},en"))
    }

    fn connect_subtitle_search(self: &Rc<App>, window: &SubtitleWindow) {
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_search(move || {
            if let Some(window) = weak.upgrade() {
                app.search_subtitles(&window, false);
            }
        });
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_take(move |number| {
            if let Some(window) = weak.upgrade() {
                app.take_subtitles(&window, number);
            }
        });
        window.on_open_service(|| super::plugins::open_address(SERVICE));
        let (app, weak) = (self.clone(), window.as_weak());
        window.on_open_site(move || {
            let Some(window) = weak.upgrade() else { return };
            if let Some((_, address)) = site(&app.settings.borrow().subtitle_site, &window.get_words()) {
                super::plugins::open_address(&address);
            }
        });
        let weak = window.as_weak();
        window.on_done(move || {
            if let Some(window) = weak.upgrade() {
                let _ = window.hide();
            }
        });
    }

    fn tell_subtitles(&self, window: &SubtitleWindow, order: &Order) {
        let mut worker = self.subtitle_search.worker.borrow_mut();
        if worker.is_none() {
            let started = self.plugin(SUBTITLES).ok_or_else(|| "plugins/subtitles".to_string());
            match started.and_then(|plugin| Worker::start(&plugin.path()?)) {
                Ok(started) => *worker = Some(started),
                Err(reason) => {
                    return window.set_message(Words::get(window).invoke_subtitles_failed(reason.into()))
                }
            }
        }
        if worker.as_mut().is_some_and(|worker| worker.say(order)) {
            window.set_busy(true);
            window.set_message(SharedString::new());
        } else {
            *worker = None;
            window.set_message(Words::get(window).invoke_subtitles_failed("the plugin has ended".into()));
        }
    }

    /// `by_file`: first those that were made for exactly this file.
    fn search_subtitles(&self, window: &SubtitleWindow, by_file: bool) {
        let languages = codes(&window.get_languages());
        if languages.is_empty() || window.get_busy() {
            return;
        }
        if languages != self.subtitle_languages() {
            self.settings.borrow_mut().subtitle_languages = languages.clone();
            self.settings.borrow().save();
        }
        self.show_found(window, Vec::new());
        let film = self.subtitle_search.film.borrow().clone();
        let path = if by_file && Path::new(&film).is_file() { film } else { String::new() };
        self.tell_subtitles(window, &Order::Search { path, words: window.get_words().into(), languages });
    }

    fn take_subtitles(&self, window: &SubtitleWindow, number: i32) {
        let chosen =
            usize::try_from(number).ok().and_then(|at| self.subtitle_search.found.borrow().get(at).cloned());
        let Some(chosen) = chosen.filter(|_| !window.get_busy()) else { return };
        let instead = crate::settings::recent().map(|file| file.with_file_name("subtitles"));
        let order = Order::Take {
            id: chosen.id,
            language: chosen.language,
            path: self.subtitle_search.film.borrow().clone(),
            words: window.get_words().into(),
            instead: instead.unwrap_or_else(|| PathBuf::from("subtitles")).to_string_lossy().into_owned(),
        };
        self.tell_subtitles(window, &order);
    }

    fn show_found(&self, window: &SubtitleWindow, found: Vec<Subtitle>) {
        let row = |one: &Subtitle| FoundSubtitle {
            language: language(&one.language).into(),
            release: one.release.as_str().into(),
            downloads: thousands(one.downloads).into(),
            exact: one.exact,
            hearing: one.hearing,
            machine: one.machine,
        };
        let rows: Vec<FoundSubtitle> = found.iter().map(row).collect();
        window.set_chosen(if rows.is_empty() { -1 } else { 0 });
        window.set_found(ModelRc::new(VecModel::from(rows)));
        self.subtitle_search.found.replace(found);
    }

    /// Ten times a second.
    pub fn watch_subtitle_search(&self) {
        let heard = match &*self.subtitle_search.worker.borrow() {
            Some(worker) => worker.hear(),
            None => return,
        };
        let borrowed = self.subtitle_search.window.borrow();
        let Some(window) = &*borrowed else { return };
        let words = Words::get(window);
        let answer = match heard {
            Ok(Some(answer)) => answer,
            Ok(None) => return,
            Err(()) => {
                self.subtitle_search.worker.replace(None);
                Answer::Failed { why: Why::Strange, reason: "the plugin has ended".into() }
            }
        };
        window.set_busy(false);
        match answer {
            Answer::Found { subtitles } => {
                if subtitles.is_empty() {
                    window.set_message(words.invoke_no_subtitles_found());
                }
                self.show_found(window, subtitles);
            }
            Answer::Taken { path, left } => {
                window.set_message(
                    words.invoke_subtitles_taken(path.as_str().into(), left.map_or(-1, |left| left as i32)),
                );
                // (Meanwhile another film may play.)
                if self.player.state().file.as_deref() == Some(self.subtitle_search.film.borrow().as_str()) {
                    self.chose_track(Kind::Subtitle);
                    self.player.add(Kind::Subtitle, &path);
                }
            }
            Answer::Failed { why, reason } => window.set_message(match why {
                Why::NoKey => words.invoke_subtitles_no_key(),
                Why::Limit => words.invoke_subtitles_limit(hours_left()),
                Why::Network => words.invoke_subtitles_no_network(reason.into()),
                Why::Refused | Why::Strange => words.invoke_subtitles_failed(reason.into()),
                Why::Write => words.invoke_subtitles_not_written(reason.into()),
            }),
        }
    }

    pub fn end_subtitle_search(&self) {
        drop(self.subtitle_search.worker.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_film() {
        for (name, words) in [
            ("The.Film.1999.1080p.BluRay.x264-ABC.mkv", "The Film 1999"),
            ("Series.Name.S02E05.720p.WEB-DL.mkv", "Series Name S02E05"),
            ("[Group] Őszi film (2021) [HUN].mkv", "Őszi film 2021"),
            ("2012.2009.BDRip.avi", "2012 2009"),
            ("Őszi film.mkv", "Őszi film"),
            ("Another_One-x265.mkv", "Another One-x265"),
            ("Movie.x265-GRP.mkv", "Movie"),
            ("1080p.mkv", "1080p"),
        ] {
            assert_eq!(words_of(name), words, "{name}");
        }
    }

    #[test]
    fn another_website() {
        let usual = site(crate::settings::SUBTITLE_SITE, "Őszi film & 1").unwrap();
        assert_eq!(
            usual,
            (
                "feliratok.eu".into(),
                "https://feliratok.eu/index.php?search=%C5%90szi%20film%20%26%201".into()
            )
        );
        assert_eq!(site("http://www.a.org/", "x").unwrap().1, "http://www.a.org/");
        for bad in [
            "",
            "feliratok.eu",
            "file:///etc/passwd",
            "https://",
            "https://a.eu/ --x",
            "https://a.eu/\"&calc",
        ] {
            assert_eq!(site(bad, "x"), None, "{bad}");
        }
    }

    #[test]
    fn languages_and_numbers() {
        assert_eq!(codes("HU, en;de  hu pt-br x toolong 12"), ["hu", "en", "de", "pt-br"]);
        assert!(codes(" , ").is_empty());
        assert_eq!((thousands(7), thousands(1234567)), ("7".into(), "1\u{202f}234\u{202f}567".into()));
        assert!((1..=24).contains(&hours_left()));
    }
}
