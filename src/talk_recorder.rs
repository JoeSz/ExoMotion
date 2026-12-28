//! What ExoMotion and the plugin that records tell each other: both are compiled with this file. (docs/plugins.md, "A recorder")
use serde::{Deserialize, Serialize};

/// What is recorded. The handles are those of Windows, the places are pixels of the whole desktop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Screen {
        handle: i64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    /// A part of the screen with this handle.
    Area {
        handle: i64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Window {
        handle: i64,
        process: u32,
    },
    /// Only the camera.
    Camera {
        id: String,
    },
    /// Linux with Wayland: the desktop asks the user what it shall be, when it begins.
    Portal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    /// Of a window its title, of a screen its size.
    pub name: String,
    #[serde(flatten)]
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Microphone {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Heard {
    /// Everything that the computer plays.
    Computer,
    /// Only this process and those that it has started.
    Program { process: u32 },
    /// Empty: the usual one.
    Microphone { id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    /// Of the track, for people.
    pub name: String,
    #[serde(flatten)]
    pub from: Heard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub ffmpeg: String,
    /// As in the answer `way`.
    pub way: String,
    pub coder: String,
    pub source: Source,
    pub sounds: Vec<Sound>,
    pub pointer: bool,
    pub clicks: bool,
    pub fps: i32,
    /// 0 small files, 1 good, 2 best.
    pub quality: i32,
    pub mp4: bool,
    /// The file that shall come out of it. Not used with `keep`.
    pub path: String,
    /// Not 0: only the last minutes are kept, until `save`.
    #[serde(default)]
    pub keep: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Order {
    /// Without the windows of this process.
    Sources {
        without: u32,
    },
    Microphones,
    Cameras {
        ffmpeg: String,
    },
    /// In a small window at the corner of this source, always in front.
    ShowCamera {
        ffmpeg: String,
        id: String,
        inside: Source,
    },
    HideCamera,
    SelectArea,
    /// Which way works best here?
    FindWay {
        ffmpeg: String,
        source: Source,
    },
    Start(Start),
    Pause,
    GoOn,
    /// The last minutes into this file; the keeping goes on.
    Save {
        path: String,
    },
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Answer {
    Sources {
        sources: Vec<Listed>,
    },
    Microphones {
        microphones: Vec<Microphone>,
    },
    Cameras {
        cameras: Vec<Camera>,
    },
    /// It cannot be shown (any more).
    NoCamera {
        reason: String,
    },
    Area {
        source: Source,
    },
    NoArea,
    Way {
        way: String,
        coder: String,
    },
    NoWay,
    Progress {
        seconds: f64,
        bytes: u64,
        lost: u64,
    },
    Paused,
    GoesOn,
    /// A track without sound, and why.
    Silent {
        text: String,
    },
    Recorded {
        path: String,
    },
    /// After `save`.
    Saved {
        path: String,
    },
    NotSaved {
        reason: String,
    },
    /// The last minutes are not kept any more.
    Ended,
    Failed {
        #[serde(default)]
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::{pack, unpack};

    #[test]
    fn the_messages_look_as_in_the_docs() {
        let screen = Source::Screen { handle: -65537, x: -1920, y: 0, width: 1920, height: 1080 };
        let microphone = Heard::Microphone { id: "{0.0.1}".into() };
        let start = Order::Start(Start {
            ffmpeg: "C:\\ffmpeg.exe".into(),
            way: "gdi".into(),
            coder: "x264".into(),
            source: screen.clone(),
            sounds: vec![
                Sound { name: "Program".into(), from: Heard::Program { process: 7 } },
                Sound { name: "Mikrofon".into(), from: microphone },
            ],
            pointer: true,
            clicks: false,
            fps: 60,
            quality: 1,
            mp4: false,
            path: "C:\\Vidéo\\a.mkv".into(),
            keep: 0,
        });
        let line = pack(&start);
        for part in [
            r#"{"type":"start","#,
            r#""source":{"kind":"screen","handle":-65537,"x":-1920,"#,
            r#"{"name":"Program","kind":"program","process":7}"#,
            r#"{"name":"Mikrofon","kind":"microphone","id":"{0.0.1}"}"#,
        ] {
            assert!(line.contains(part), "{part} in {line}");
        }
        assert_eq!(unpack(&line), Some(start));
        let listed =
            Answer::Sources { sources: vec![Listed { name: "1920 × 1080".into(), source: screen }] };
        assert_eq!(unpack(&pack(&listed)), Some(listed));
        assert_eq!(unpack(r#"{"type":"failed"}"#), Some(Answer::Failed { reason: String::new() }));
    }
}
