//! The messages between ExoMotion and a plugin that is a program: one JSON object in each line, its kind in the field "type".
//! (docs/plugins.md; the same form as in ExoImageViewer.)
use serde::{de::DeserializeOwned, Serialize};

/// Without the end of the line.
pub fn pack(message: &impl Serialize) -> String {
    serde_json::to_string(message).unwrap_or_default()
}

/// `None`: not a message, or one that this version does not know. Fields that it does not know are left out.
pub fn unpack<T: DeserializeOwned>(line: &str) -> Option<T> {
    serde_json::from_str(line.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "type", rename_all = "kebab-case")]
    enum Message {
        GoOn,
        Text { text: String },
    }

    #[test]
    fn every_text_arrives_as_it_was() {
        let message = Message::Text { text: "C:\\new\\tab.mkv \"two\"\r\nlines\tŐszi".into() };
        let line = pack(&message);
        assert!(!line.contains(['\n', '\r']) && line.starts_with(r#"{"type":"text","#), "{line}");
        assert_eq!(unpack(&format!("{line}\r\n")), Some(message));
        assert_eq!(pack(&Message::GoOn), r#"{"type":"go-on"}"#);
    }

    #[test]
    fn what_is_not_known_is_left_out() {
        assert_eq!(unpack(r#"{"later":[1],"type":"go-on"}"#), Some(Message::GoOn));
        for line in ["", "Loading…", "7", r#"{"type":"later"}"#, r#"{"type":"text"}"#, r#"{"type":"te"#] {
            assert_eq!(unpack::<Message>(line), None, "{line}");
        }
    }
}
