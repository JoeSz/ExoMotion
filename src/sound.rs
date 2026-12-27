//! The sound on its way to the loudspeakers: equalizer, quiet and loud parts nearer to each other, which channels, and Dolby Digital for
//! an amplifier. Nothing here knows of mpv but the names of its filters.
use serde::{Deserialize, Serialize};

/// In Hz, in the order of `Bands`.
pub const FREQUENCIES: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
/// In dB.
pub const MOST: i32 = 12;
pub type Bands = [i32; 10];

/// In the order of `Words.preset` in ui/words.slint.
pub const PRESETS: [Bands; 5] = [
    [0; 10],
    // More bass, more treble, clear speech, for a low volume.
    [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 2, 4, 5, 6],
    [-6, -4, -2, 0, 2, 4, 5, 3, 0, -2],
    [6, 4, 2, 0, -1, -1, 0, 1, 3, 4],
];

/// Music as loud as other music, by what its files say about that (ReplayGain).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evenly {
    #[default]
    No,
    Songs,
    /// The songs of an album stay as different as they are meant to be.
    Albums,
}

pub const EVENLY: [Evenly; 3] = [Evenly::No, Evenly::Songs, Evenly::Albums];

impl Evenly {
    /// The options of mpv. (A file that says nothing is made more quiet by about as much as the others usually are.)
    pub fn options(self) -> [(&'static str, &'static str); 2] {
        match self {
            Evenly::No => [("replaygain", "no"), ("replaygain-fallback", "0")],
            Evenly::Songs => [("replaygain", "track"), ("replaygain-fallback", "-6")],
            Evenly::Albums => [("replaygain", "album"), ("replaygain-fallback", "-6")],
        }
    }
}

/// Loudspeakers around the head, for two ears: what comes from the side reaches the other ear a little later, more quiet and
/// duller. So a film with 5.1 or 7.1 has places in the headphones, too. Only usual filters, no measured head.
pub fn for_headphones() -> String {
    // The channels that are heard directly; and for each direction: which ones cross over, how much later (at 48 kHz), and how dull.
    let near = "pan=stereo|c0=0.9*FL+0.64*FC+0.5*LFE+0.9*SL+0.75*BL|c1=0.9*FR+0.64*FC+0.5*LFE+0.9*SR+0.75*BR";
    let far = |left: &str, right: &str, later: u32, dull: i32, part: f64| {
        format!("pan=stereo|c0={part}*{right}|c1={part}*{left},adelay={later}S|{later}S,highshelf=f=1500:g={dull}")
    };
    format!(
        "@exo-headphones:lavfi=[aresample=48000,aformat=channel_layouts=7.1,asplit=4[n][f][s][b];[n]{near}[no];[f]{}[fo];[s]{}[so];\
         [b]{}[bo];[no][fo][so][bo]amix=inputs=4:normalize=0,volume=-4dB,alimiter=limit=0.97:level=0]",
        far("FL", "FR", 12, -8, 0.55),
        far("SL", "SR", 31, -14, 0.5),
        far("BL", "BR", 22, -12, 0.45)
    )
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Channels {
    #[default]
    AsIs,
    Mono,
    Left,
    Right,
    Swapped,
}

pub const CHANNELS: [Channels; 5] =
    [Channels::AsIs, Channels::Mono, Channels::Left, Channels::Right, Channels::Swapped];

/// What belongs to one video. The equalizer is the same for all of them, unless a video has its own. (The owner, 2026-12-26.)
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Sound {
    /// Quiet and loud parts nearer to each other.
    pub level: bool,
    pub channels: Channels,
    pub own_bands: Option<Bands>,
}

impl Sound {
    /// What makes sense for every video.
    pub fn for_all(&self) -> Sound {
        Sound { level: self.level, ..Sound::default() }
    }

    /// The filters of mpv. `bands`: the equalizer for all videos.
    pub fn filters(&self, bands: &Bands, dolby_digital: bool) -> String {
        let mut filters = Vec::new();
        let bands = self.own_bands.as_ref().unwrap_or(bands);
        if bands.iter().any(|gain| *gain != 0) {
            // Made more quiet first by as much as the loudest band gets: otherwise it distorts. (Old recordings with a low
            // sampling rate have nothing at 16 kHz, there the filter would not know what to do.)
            let most = bands.iter().max().copied().unwrap_or(0).max(0);
            let band = |(gain, frequency): (&i32, &u32)| format!("equalizer=f={frequency}:t=o:w=1:g={gain}");
            let bands = bands.iter().zip(&FREQUENCIES).filter(|(gain, _)| **gain != 0).map(band);
            let bands = bands.collect::<Vec<_>>().join(",");
            filters.push(format!("@exo-equalizer:lavfi=[aresample=48000,volume=-{most}dB,{bands}]"));
        }
        if self.level {
            filters.push("@exo-level:lavfi=[dynaudnorm=f=250:g=11:p=0.9:m=8:r=0.25]".into());
        }
        let stereo = |left: &str, right: &str| {
            format!("@exo-channels:lavfi=[aformat=channel_layouts=stereo,pan=stereo|c0={left}|c1={right}]")
        };
        match self.channels {
            Channels::AsIs => {}
            Channels::Mono => filters.push(stereo("0.5*c0+0.5*c1", "0.5*c0+0.5*c1")),
            Channels::Left => filters.push(stereo("c0", "c0")),
            Channels::Right => filters.push(stereo("c1", "c1")),
            Channels::Swapped => filters.push(stereo("c1", "c0")),
        }
        if dolby_digital {
            filters.push("lavcac3enc".into());
        }
        filters.join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_done_without_being_asked() {
        assert_eq!(Sound::default().filters(&PRESETS[0], false), "");
        assert_eq!(Sound::default().filters(&PRESETS[0], true), "lavcac3enc");
    }

    #[test]
    fn a_video_may_have_its_own_equalizer() {
        let all = PRESETS[1];
        let mut sound = Sound::default();
        assert!(sound.filters(&all, false).contains("volume=-6dB,equalizer=f=31:t=o:w=1:g=6,"));
        sound.own_bands = Some(PRESETS[0]);
        assert_eq!(sound.filters(&all, false), "");
        // Only less: nothing has to be made more quiet.
        sound.own_bands = Some([0, 0, 0, 0, 0, -3, 0, 0, 0, 0]);
        let less = "@exo-equalizer:lavfi=[aresample=48000,volume=-0dB,equalizer=f=1000:t=o:w=1:g=-3]";
        assert_eq!(sound.filters(&all, false), less);
    }

    #[test]
    fn headphones() {
        let filter = for_headphones();
        assert!(
            filter.starts_with("@exo-headphones:lavfi=[aresample") && filter.ends_with("level=0]"),
            "{filter}"
        );
        assert!(
            filter.contains("[s]pan=stereo|c0=0.5*SR|c1=0.5*SL,adelay=31S|31S,highshelf=f=1500:g=-14[so]"),
            "{filter}"
        );
        assert_eq!(filter.matches('[').count(), filter.matches(']').count());
    }

    #[test]
    fn the_encoder_comes_last() {
        let sound = Sound { level: true, channels: Channels::Swapped, own_bands: None };
        let filters = sound.filters(&PRESETS[0], true);
        assert!(
            filters.starts_with("@exo-level:") && filters.ends_with("|c0=c1|c1=c0],lavcac3enc"),
            "{filters}"
        );
        assert_eq!(sound.for_all(), Sound { level: true, ..Sound::default() });
    }
}
