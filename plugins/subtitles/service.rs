//! OpenSubtitles.com: <https://opensubtitles.stoplight.io/docs/opensubtitles-api>. One key for the program, no account: five downloads a day.
use crate::talk_subtitles::{Subtitle, Why};
use serde_json::{json, Value};
use std::time::Duration;

const SERVICE: &str = "https://api.opensubtitles.com/api/v1";
/// Comes from the file opensubtitles.key while it is built (plugins/build.rs); that file is not in the public code.
const KEY: Option<&str> = option_env!("EXO_OPENSUBTITLES_KEY");
const LONGEST: u64 = 5 * 1024 * 1024;

pub type Problem = (Why, String);

pub struct Service {
    agent: ureq::Agent,
    address: String,
    key: String,
    /// Only in trials: an imitated service on this computer.
    trial: bool,
}

impl Service {
    pub fn new() -> Service {
        let imitated = std::env::var("EXOMOTION_SUBTITLES_SERVICE").ok();
        let imitated = imitated.filter(|address| address.starts_with("http://127.0.0.1:"));
        let trial = imitated.is_some();
        let agent = ureq::Agent::config_builder()
            .https_only(!trial)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(concat!("ExoMotion v", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let key = if trial { "trial" } else { KEY.unwrap_or_default().trim() };
        Service { agent, address: imitated.unwrap_or_else(|| SERVICE.into()), key: key.into(), trial }
    }

    /// The number of the answer, and its text.
    fn ask(&self, path: &str, body: Option<&Value>) -> Result<(u16, String), Problem> {
        if self.key.is_empty() {
            return Err((Why::NoKey, String::new()));
        }
        let address = format!("{}{path}", self.address);
        let network = |err: ureq::Error| (Why::Network, err.to_string());
        let once = || {
            let answer = match body {
                None => self.agent.get(&address).header("Api-Key", &self.key).header("Accept", "*/*").call(),
                Some(body) => {
                    (self.agent.post(&address).header("Api-Key", &self.key).header("Accept", "*/*"))
                        .header("Content-Type", "application/json")
                        .send(body.to_string())
                }
            };
            let mut answer = answer.map_err(network)?;
            let text = answer.body_mut().with_config().limit(LONGEST).read_to_string().map_err(network)?;
            Ok((answer.status().as_u16(), text))
        };
        match once()? {
            // (Too many at once, or a trouble of the moment: once more after a second, as the service asks for.)
            (429 | 500..=599, _) => {
                std::thread::sleep(Duration::from_millis(1100));
                once()
            }
            good => Ok(good),
        }
    }

    pub fn search(
        &self,
        print: Option<&str>,
        words: &str,
        languages: &[String],
    ) -> Result<Vec<Subtitle>, Problem> {
        let (status, text) = self.ask(&question(print, words, languages), None)?;
        if status != 200 {
            return Err(problem(status, &text));
        }
        let mut all = results(&text).ok_or((Why::Strange, String::new()))?;
        if print.is_some() {
            // (The service also gives others of the same film; the words find those better.)
            all.retain(|one| one.exact);
        }
        sort(&mut all, languages);
        Ok(all)
    }

    /// The content of the file, and how many more may be loaded today.
    pub fn take(&self, id: u64) -> Result<(String, Option<i64>), Problem> {
        let (status, text) = self.ask("/download", Some(&json!({ "file_id": id, "sub_format": "srt" })))?;
        if status != 200 {
            return Err(problem(status, &text));
        }
        let told: Value = serde_json::from_str(&text).unwrap_or_default();
        let link =
            told["link"].as_str().filter(|link| self.is_theirs(link)).ok_or((Why::Strange, String::new()))?;
        // (Without the key: it is not needed there.)
        let network = |err: ureq::Error| (Why::Network, err.to_string());
        let mut answer = self.agent.get(link).call().map_err(network)?;
        if answer.status().as_u16() != 200 {
            return Err((Why::Network, answer.status().to_string()));
        }
        let content = answer.body_mut().with_config().limit(LONGEST).read_to_string().map_err(network)?;
        if !is_subtitles(&content) {
            return Err((Why::Strange, String::new()));
        }
        Ok((content, told["remaining"].as_i64()))
    }

    /// Nothing is loaded from anywhere else.
    fn is_theirs(&self, link: &str) -> bool {
        let Some(rest) = link.strip_prefix("https://") else {
            return self.trial && link.starts_with("http://127.0.0.1:");
        };
        let host = rest.split(['/', '?', '#', ':']).next().unwrap_or_default().to_lowercase();
        !host.contains('@')
            && ["opensubtitles.com", "opensubtitles.org"]
                .iter()
                .any(|own| host == *own || host.strip_suffix(own).is_some_and(|before| before.ends_with('.')))
    }
}

fn problem(status: u16, text: &str) -> Problem {
    let told: Value = serde_json::from_str(text).unwrap_or_default();
    let message = told["message"].as_str().unwrap_or_default().trim().chars().take(200).collect::<String>();
    let nothing_left = told["remaining"].as_i64().is_some_and(|left| left <= 0);
    match status {
        406 if nothing_left => (Why::Limit, message),
        401 | 403 => (Why::Refused, message),
        _ => (Why::Strange, format!("{status} {message}").trim().into()),
    }
}

/// `The.Film.S02E05` → the words without it, 2, 5.
fn episode(words: &str) -> (String, Option<(u32, u32)>) {
    let numbers = |word: &str| -> Option<(u32, u32)> {
        let word = word.to_lowercase();
        let (season, episode) = match word.strip_prefix('s') {
            Some(rest) => rest.split_once('e')?,
            None => word.split_once('x')?,
        };
        let number = |text: &str| {
            let good = (1..=3).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
            good.then(|| text.parse().ok()).flatten()
        };
        Some((number(season)?, number(episode)?))
    };
    let found = words.split_whitespace().find_map(numbers);
    let rest: Vec<&str> = words.split_whitespace().filter(|word| numbers(word).is_none()).collect();
    (rest.join(" "), found)
}

fn in_address(text: &str) -> String {
    let mut all = String::new();
    for byte in text.to_lowercase().bytes() {
        match byte {
            b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b',' => all.push(byte as char),
            b' ' => all.push('+'),
            _ => all += &format!("%{byte:02X}"),
        }
    }
    all
}

/// As the service wants it: the names sorted, everything in small letters.
fn question(print: Option<&str>, words: &str, languages: &[String]) -> String {
    let mut sorted: Vec<&str> = languages.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut parts = Vec::new();
    match print {
        Some(print) => parts.extend([("languages", sorted.join(",")), ("moviehash", print.into())]),
        None => {
            let (words, episode) = episode(words);
            if let Some((_, number)) = episode {
                parts.push(("episode_number", number.to_string()));
            }
            parts.extend([("languages", sorted.join(",")), ("query", words)]);
            if let Some((season, _)) = episode {
                parts.push(("season_number", season.to_string()));
            }
        }
    }
    parts.retain(|(_, value)| !value.is_empty());
    let parts: Vec<String> =
        parts.iter().map(|(name, value)| format!("{name}={}", in_address(value))).collect();
    format!("/subtitles?{}", parts.join("&"))
}

fn results(text: &str) -> Option<Vec<Subtitle>> {
    let told: Value = serde_json::from_str(text).ok()?;
    let one = |entry: &Value| {
        let about = &entry["attributes"];
        // (Those for films on several discs do not fit one file.)
        let [file] = about["files"].as_array()?.as_slice() else { return None };
        let release = about["release"].as_str().filter(|release| !release.trim().is_empty());
        let release = release.or(file["file_name"].as_str()).unwrap_or_default();
        let yes = |name: &str| about[name].as_bool().unwrap_or(false);
        Some(Subtitle {
            id: file["file_id"].as_u64()?,
            language: about["language"].as_str()?.to_lowercase(),
            release: release.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect(),
            downloads: about["download_count"].as_u64().unwrap_or(0),
            exact: yes("moviehash_match"),
            hearing: yes("hearing_impaired"),
            machine: yes("ai_translated") || yes("machine_translated"),
        })
    };
    Some(told["data"].as_array()?.iter().filter_map(one).collect())
}

/// Those for exactly this file, then by the wish of the user, then what most have taken.
fn sort(all: &mut [Subtitle], languages: &[String]) {
    let wish = |one: &Subtitle| {
        let place = languages.iter().position(|language| one.language.starts_with(language.as_str()));
        place.unwrap_or(languages.len())
    };
    all.sort_by_key(|one| (!one.exact, wish(one), one.machine, std::cmp::Reverse(one.downloads)));
}

/// Text with times in it, no page of a website.
fn is_subtitles(text: &str) -> bool {
    text.contains("-->") && !text.contains('\0') && !text.trim_start().starts_with('<')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question() {
        let languages = ["hu".to_string(), "en".into(), "hu".into()];
        assert_eq!(
            question(Some("8e245d9679d31e12"), "x", &languages),
            "/subtitles?languages=en,hu&moviehash=8e245d9679d31e12"
        );
        assert_eq!(
            question(None, "Őszi Film & 1999", &languages),
            "/subtitles?languages=en,hu&query=%C5%91szi+film+%26+1999"
        );
        assert_eq!(
            question(None, "The Series S02E05", &languages),
            "/subtitles?episode_number=5&languages=en,hu&query=the+series&season_number=2"
        );
        assert_eq!(episode("Series 2x05"), ("Series".into(), Some((2, 5))));
        assert_eq!(episode("Six 1920x1080 sex"), ("Six 1920x1080 sex".into(), None));
    }

    #[test]
    fn the_answer() {
        let entry = |id: u64, language: &str, more: Value| {
            let mut about = json!({ "language": language, "release": " A \n film ", "files": [{ "file_id": id, "file_name": "n" }] });
            about.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            json!({ "id": "1", "attributes": about })
        };
        let text = json!({ "data": [
            entry(1, "en", json!({ "download_count": 900 })),
            entry(2, "hu", json!({ "download_count": 5, "hearing_impaired": true })),
            entry(3, "hu", json!({ "download_count": 7, "ai_translated": true })),
            entry(4, "en", json!({ "moviehash_match": true, "release": null })),
            entry(5, "hu", json!({ "files": [{ "file_id": 5 }, { "file_id": 6 }] })),
            { "attributes": {} },
        ] });
        let mut all = results(&text.to_string()).unwrap();
        sort(&mut all, &["hu".into(), "en".into()]);
        assert_eq!(all.iter().map(|one| one.id).collect::<Vec<_>>(), [4, 2, 3, 1]);
        assert_eq!((all[0].release.as_str(), all[1].release.as_str()), ("n", "A film"));
        assert!(all[0].exact && all[1].hearing && all[2].machine);
        assert_eq!((results("no"), results("{}")), (None, None));
    }

    #[test]
    fn what_goes_wrong() {
        let limit =
            r#"{"requests":6,"remaining":-1,"message":"You have downloaded your allowed 5 subtitles"}"#;
        assert_eq!(problem(406, limit).0, Why::Limit);
        assert_eq!(problem(406, r#"{"message":"Invalid file_id","status":406}"#).0, Why::Strange);
        assert_eq!(problem(403, r#"{"message":"You cannot consume this service"}"#).0, Why::Refused);
        assert_eq!(problem(502, "<html>"), (Why::Strange, "502".into()));
    }

    #[test]
    fn only_from_there() {
        let service = Service { trial: false, ..Service::new() };
        assert!(service.is_theirs("https://www.opensubtitles.com/download/A1/subfile/x.srt"));
        for other in [
            "http://www.opensubtitles.com/x",
            "https://opensubtitles.com.evil.example/x",
            "https://evilopensubtitles.com/x",
            "https://opensubtitles.com@evil.example/x",
            "http://127.0.0.1:9/x",
        ] {
            assert!(!service.is_theirs(other), "{other}");
        }
        assert!(is_subtitles("1\n00:00:01,000 --> 00:00:02,000\nA\n"));
        assert!(
            !is_subtitles("<!DOCTYPE html><!-- --> -->") && !is_subtitles("PK\0-->") && !is_subtitles("")
        );
    }
}
