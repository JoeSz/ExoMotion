//! Subtitles from the internet: a website that the user can choose is opened in the browser, with the name of the film. The program itself asks nobody.
//! (Until 0.23.0 there was a search at OpenSubtitles.com, too: plugins/subtitles in the history.)
use super::App;
use crate::MainWindow;
use std::path::Path;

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

impl App {
    /// The entry in the menu, and the button: only when there is a website for it.
    pub fn fit_subtitle_site(&self, window: &MainWindow) {
        window.set_can_find_subtitles(site(&self.settings.borrow().subtitle_site, "").is_some());
    }

    pub fn find_subtitles(&self) {
        let state = self.player.state();
        let Some(file) = &state.file else { return };
        let words = words_of(&crate::player::name(file));
        let words = if words.is_empty() { state.title() } else { words };
        if let Some((_, address)) = site(&self.settings.borrow().subtitle_site, &words) {
            super::plugins::open_address(&address);
        }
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
}
