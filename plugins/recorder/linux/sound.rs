//! Linux: the sound of the computer, or a microphone. ffmpeg takes both from the sound server (PulseAudio, or PipeWire in its place).
use std::process::Command;

/// Where a sound comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum From {
    Computer,
    /// (Not offered on Linux until now: everything is recorded instead.)
    Program(#[allow(dead_code)] u32),
    /// `None`: the usual one.
    Microphone(Option<String>),
}

/// Not a real microphone but a tone, for trials.
const TEST: &str = "test";

/// ffmpeg does everything: nothing has to be ended.
pub struct Stream;

impl Stream {
    pub fn ask_to_end(&self) {}
    pub fn end(self) {}
}

fn pactl(words: &[&str]) -> Option<String> {
    let done = Command::new("pactl").env("LC_ALL", "C").args(words).output().ok()?;
    done.status.success().then(|| String::from_utf8_lossy(&done.stdout).trim().to_string())
}

/// What `pactl list sources` tells: the name for ffmpeg and the one for people; without the sounds of the computer itself.
fn microphones_in(told: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    for line in told.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("Name: ") {
            all.push((name.into(), name.into()));
        } else if let (Some(name), Some(last)) = (line.strip_prefix("Description: "), all.last_mut()) {
            last.1 = name.into();
        }
    }
    all.retain(|(id, _)| !id.ends_with(".monitor"));
    all
}

/// The usual one first.
pub fn microphones() -> Vec<(String, String)> {
    let mut all = pactl(&["list", "sources"]).map(|told| microphones_in(&told)).unwrap_or_default();
    let usual = pactl(&["get-default-source"]).unwrap_or_default();
    all.sort_by_key(|(id, _)| *id != usual);
    all
}

/// The words for ffmpeg. `failed` hears why a track stays silent.
pub fn start(from: &From, failed: impl FnOnce(String)) -> (Stream, Vec<String>) {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(String::from).collect() };
    let device = match from {
        From::Microphone(Some(id)) if id == TEST => {
            return (Stream, words("-re -f lavfi -i sine=frequency=440:sample_rate=48000"));
        }
        From::Microphone(Some(id)) => id.clone(),
        From::Microphone(None) => "@DEFAULT_SOURCE@".into(),
        From::Computer | From::Program(_) => match pactl(&["get-default-sink"]) {
            Some(sink) if !sink.is_empty() => format!("{sink}.monitor"),
            _ => "@DEFAULT_MONITOR@".into(),
        },
    };
    // (Without the program `pactl` it is not known; then ffmpeg tells it.)
    let runs = Command::new("pactl").arg("info").output().map_or(true, |done| done.status.success());
    if !runs {
        failed("PulseAudio / PipeWire".into());
        return (Stream, words("-re -f lavfi -i anullsrc=r=48000:cl=stereo"));
    }
    let mut all = words("-f pulse -thread_queue_size 1024 -sample_rate 48000 -channels 2 -name ExoMotion -i");
    all.push(device);
    (Stream, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphones_have_names() {
        let told = "Source #1\n\tState: IDLE\n\tName: alsa_output.pci.monitor\n\tDescription: Monitor of Speakers\n\
                    Source #2\n\tName: alsa_input.usb-Blue\n\tDescription: Yeti Stereo Microphone\n\tDriver: x\n";
        assert_eq!(microphones_in(told), [("alsa_input.usb-Blue".into(), "Yeti Stereo Microphone".into())]);
    }
}
