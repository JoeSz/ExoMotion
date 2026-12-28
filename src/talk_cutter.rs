//! What ExoMotion and the plugin that cuts and converts tell each other: both are compiled with this file. (docs/plugins.md, "The cutter")
use serde::{Deserialize, Serialize};

/// Where the programs are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tools {
    pub ffmpeg: String,
    pub ffprobe: String,
}

/// A part of a file, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub from: f64,
    pub to: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    pub path: String,
    pub parts: Vec<Span>,
    /// To the picture; else it begins at the key picture before.
    pub exact: bool,
    /// All parts in one file, else each in its own.
    pub together: bool,
    /// Comes into the name of the new file: "cut" in the language of the user.
    pub word: String,
    /// For the case that nothing can be written beside the file.
    pub otherwise: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Video {
    #[default]
    X265,
    X264,
    Av1,
    /// The graphics card: quick, but larger files.
    Card,
    /// Nothing is packed again.
    Copy,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speed {
    #[default]
    Medium,
    Slow,
    Slower,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hdr {
    #[default]
    Keep,
    /// Into usual colours.
    Sdr,
    /// Leave such files out.
    Skip,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Audio {
    /// Packs a track again only when that saves something.
    #[default]
    Smart,
    Copy,
    Convert,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    #[default]
    Mkv,
    Mp4,
    Webm,
    /// As the file is.
    Keep,
    /// Only the sound.
    Mp3,
    M4a,
    Flac,
}

/// How it is converted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wishes {
    pub video: Video,
    /// Smaller: finer and larger. AV1 counts differently: it has its own number.
    pub crf: i32,
    pub crf_av1: i32,
    pub speed: Speed,
    pub ten_bit: bool,
    /// Smooths less: more grain and fine detail stays, the file is larger.
    pub detail: bool,
    /// More words for x265, as "aq-strength=0.8:psy-rd=2.5".
    pub extra: String,
    /// At most so many lines; 0: as it is.
    pub height: i32,
    /// Look for black bars and cut them off.
    pub bars: bool,
    pub hdr: Hdr,
    pub audio: Audio,
    pub form: Form,
}

impl Default for Wishes {
    fn default() -> Wishes {
        Wishes {
            video: Video::X265,
            crf: 24,
            crf_av1: 30,
            speed: Speed::Medium,
            ten_bit: true,
            detail: false,
            extra: String::new(),
            height: 0,
            bars: false,
            hdr: Hdr::Keep,
            audio: Audio::Smart,
            form: Form::Mkv,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub path: String,
    /// Only these parts, one after the other; empty: everything.
    #[serde(default)]
    pub parts: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Convert {
    pub jobs: Vec<Job>,
    pub wishes: Wishes,
    /// Not 0: only so many seconds from the middle of the first file, into the folder for temporary files.
    #[serde(default)]
    pub trial: u32,
    pub otherwise: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Order {
    /// Always the first one.
    Tools(Tools),
    /// What is in these files, or in all videos of these folders?
    Look {
        paths: Vec<String>,
        /// Also in the folders below.
        below: bool,
    },
    /// Where would these parts begin without packing again?
    Keys {
        path: String,
        parts: Vec<Span>,
    },
    Cut(Cut),
    Convert(Convert),
    Pause,
    GoOn,
    /// The next file.
    Skip,
    Cancel,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub seconds: f64,
    pub bytes: u64,
    pub width: i32,
    pub height: i32,
    /// As ffmpeg calls it: "hevc".
    pub video: String,
    /// "", "HDR10", "HLG" or "Dolby Vision"
    pub hdr: String,
    /// A track with Dolby Atmos or DTS:X: that would be lost.
    pub spatial: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum End {
    Done,
    Skipped,
    Failed,
}

/// Why a file was left out, or what is special in the new one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Note {
    /// The new file is there already.
    ThereAlready,
    NoVideo,
    IsHdr,
    IsDolbyVision,
    ByUser,
    /// Subtitles that are pictures do not fit into this form.
    WithoutPictureSubtitles,
    ToSdr,
    /// The new file has lost what makes it HDR.
    HdrLost,
    /// It could not be joined exactly: the whole part was packed again.
    PackedAgain,
    /// It could not be cut exactly: it begins at the key picture.
    NotExact,
    /// How bright each scene is meant to be (HDR10+) is not in the new file; it is usual HDR10 now.
    HdrPlusLost,
    /// The black bars were not cut off, because Dolby Vision tells where they are.
    BarsStay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Answer {
    Looked {
        path: String,
        about: About,
    },
    LookedAll,
    /// For every part where it would begin.
    Keys {
        path: String,
        begins: Vec<f64>,
    },
    Progress {
        /// Which file, from 0.
        number: usize,
        /// Of this file, from 0 to 1.
        value: f64,
        all: f64,
        /// So many times as quick as playing it.
        speed: f64,
        /// So many seconds are left for everything; negative: not known yet.
        left: f64,
        /// So large this file will probably be.
        bytes: u64,
    },
    Paused,
    GoesOn,
    /// One file is over.
    File {
        number: usize,
        end: End,
        /// The new one.
        #[serde(default)]
        path: String,
        #[serde(default)]
        reason: String,
        notes: Vec<Note>,
        before: u64,
        /// With `trial`: so large the whole file would probably be.
        after: u64,
    },
    /// All files are over.
    Finished,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::{pack, unpack};

    #[test]
    fn the_messages_look_as_in_the_docs() {
        let line = r#"{"type":"convert","jobs":[{"path":"/a b.mkv"}],"wishes":{"crf":22,"hdr":"sdr"},"otherwise":"/v"}"#;
        let Some(Order::Convert(convert)) = unpack(line) else { panic!("{line}") };
        assert_eq!((convert.wishes.crf, convert.wishes.hdr, convert.trial), (22, Hdr::Sdr, 0));
        assert!(convert.wishes.ten_bit && convert.jobs[0].parts.is_empty());
        let cut = Order::Cut(Cut {
            path: "/a.mkv".into(),
            parts: vec![Span { from: 1.5, to: 3.0 }],
            exact: true,
            together: false,
            word: "vágott".into(),
            otherwise: "/v".into(),
        });
        let line = pack(&cut);
        assert!(
            line.starts_with(r#"{"type":"cut","path":"/a.mkv","parts":[{"from":1.5,"to":3.0}]"#),
            "{line}"
        );
        assert_eq!(unpack(&line), Some(cut));
        let file = Answer::File {
            number: 0,
            end: End::Skipped,
            path: String::new(),
            reason: String::new(),
            notes: vec![Note::ThereAlready],
            before: 1,
            after: 0,
        };
        assert!(pack(&file).contains(r#""end":"skipped""#) && pack(&file).contains(r#"["there-already"]"#));
    }
}
