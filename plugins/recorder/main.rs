//! The recorder of ExoMotion, a program of its own: it goes on when the window or the player has a problem, and when ExoMotion ends
//! it finishes the file first. It is told what to do in messages (docs/plugins.md, "A recorder").
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod area;
#[cfg(windows)]
mod clicks;
#[cfg_attr(not(windows), allow(dead_code))]
mod plan;
#[cfg(windows)]
mod recording;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod sources;
#[cfg_attr(not(windows), allow(dead_code))]
#[path = "../../src/talk.rs"]
mod talk;
#[cfg_attr(not(windows), allow(dead_code))]
#[path = "../../src/talk_recorder.rs"]
mod talk_recorder;

#[cfg(not(windows))]
fn main() {
    let reason = "only for Windows until now".into();
    println!("{}", talk::pack(&talk_recorder::Answer::Failed { reason }));
}

#[cfg(windows)]
fn main() {
    work::work();
}

#[cfg(windows)]
mod work {
    use crate::clicks::Clicks;
    use crate::plan::{Coder, Source, Way, Wishes};
    use crate::recording::{find_way, News, Session};
    use crate::talk_recorder::{self as told, Answer, Heard, Listed, Microphone, Order};
    use crate::{area, sound, sources, talk};
    use std::io::{BufRead, Write};
    use std::path::Path;
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Duration;

    fn say(answer: &Answer) {
        let mut output = std::io::stdout().lock();
        // (Nobody may listen any more: the recording is finished all the same.)
        let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
    }

    /// `None`: the screen of this area is not there any more.
    fn source(wanted: &told::Source) -> Option<Source> {
        Some(match *wanted {
            told::Source::Screen { handle, x, y, width, height } => {
                Source::Screen { handle: handle as u64, x, y, width, height }
            }
            told::Source::Window { handle, .. } => Source::Window { handle: handle as u64 },
            told::Source::Area { handle, x, y, width, height } => {
                let handle = handle as u64;
                // How much of the screen is around it.
                let around = |found: sources::Found| match found.source {
                    Source::Screen {
                        handle: other,
                        x: left,
                        y: top,
                        width: all_width,
                        height: all_height,
                    } if other == handle => {
                        Some([x - left, y - top, left + all_width - x - width, top + all_height - y - height])
                    }
                    _ => None,
                };
                let cut = sources::screens().into_iter().find_map(around)?;
                Source::Area { handle, x, y, width, height, cut }
            }
        })
    }

    fn all_sources(without: u32) -> Vec<Listed> {
        let listed = |found: sources::Found| {
            let source = match found.source {
                Source::Screen { handle, x, y, width, height } => {
                    told::Source::Screen { handle: handle as i64, x, y, width, height }
                }
                Source::Window { handle } => {
                    told::Source::Window { handle: handle as i64, process: found.process }
                }
                // (Only the user can choose one.)
                Source::Area { .. } => return None,
            };
            Some(Listed { name: found.name, source })
        };
        sources::screens().into_iter().chain(sources::windows(without)).filter_map(listed).collect()
    }

    fn start(order: told::Start) -> Result<(Session, Option<Clicks>), String> {
        let way = Way::from_name(&order.way).ok_or_else(|| format!("way: {}", order.way))?;
        let coder = Coder::from_name(&order.coder).ok_or_else(|| format!("coder: {}", order.coder))?;
        let wishes = Wishes {
            source: source(&order.source).ok_or("the screen is gone")?,
            pointer: order.pointer,
            fps: order.fps,
            quality: order.quality,
            tracks: Vec::new(),
            target: order.path.into(),
        };
        let from = |heard| match heard {
            Heard::Computer => sound::From::Computer,
            Heard::Program { process } => sound::From::Program(process),
            Heard::Microphone { id } => sound::From::Microphone(Some(id).filter(|id| !id.is_empty())),
        };
        let sounds = order.sounds.into_iter().map(|sound| (sound.name, from(sound.from))).collect();
        // (In the recording of a window the ring would not be seen.)
        let clicks = order.clicks && !matches!(wishes.source, Source::Window { .. });
        let session = Session::start(Path::new(&order.ffmpeg), (way, coder), wishes, sounds, order.mp4)?;
        Ok((session, if clicks { Clicks::show() } else { None }))
    }

    pub fn work() {
        // SAFETY: a plain call, before any window. (Without it Windows tells wrong places on enlarged screens.)
        unsafe {
            use windows_sys::Win32::UI::HiDpi::{
                SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            };
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                // (What it does not know is left out.)
                let order = talk::unpack::<Order>(&line);
                if order.is_some_and(|order| send.send(order).is_err()) {
                    break;
                }
            }
        });
        let mut now: Option<(Session, Option<Clicks>)> = None;
        let mut last = None;
        let mut alone = false;
        loop {
            let order = if alone {
                std::thread::sleep(Duration::from_millis(100));
                None
            } else {
                match lines.recv_timeout(Duration::from_millis(100)) {
                    Ok(order) => Some(order),
                    Err(RecvTimeoutError::Timeout) => None,
                    // ExoMotion has ended: what is being recorded is finished.
                    Err(RecvTimeoutError::Disconnected) => {
                        alone = true;
                        Some(Order::Stop)
                    }
                }
            };
            match order {
                Some(Order::Sources { without }) => say(&Answer::Sources { sources: all_sources(without) }),
                Some(Order::Microphones) => {
                    let all = sound::microphones().into_iter();
                    let microphones = all.map(|(id, name)| Microphone { id, name }).collect();
                    say(&Answer::Microphones { microphones });
                }
                Some(Order::SelectArea) => say(&area::choose().map_or(Answer::NoArea, |area| {
                    let area::Area { monitor, x, y, width, height } = area;
                    Answer::Area {
                        source: told::Source::Area { handle: monitor as i64, x, y, width, height },
                    }
                })),
                Some(Order::FindWay { ffmpeg, source: wanted }) => {
                    let found = source(&wanted).and_then(|source| find_way(Path::new(&ffmpeg), &source));
                    say(&found.map_or(Answer::NoWay, |(way, coder)| Answer::Way {
                        way: way.name().into(),
                        coder: coder.name().into(),
                    }));
                }
                Some(Order::Start(order)) if now.is_none() => match start(order) {
                    Ok(started) => {
                        last = None;
                        now = Some(started);
                    }
                    Err(reason) => say(&Answer::Failed { reason }),
                },
                Some(Order::Pause) => {
                    if let Some((session, _)) = &mut now {
                        session.pause();
                    }
                }
                Some(Order::GoOn) => match now.as_mut().map(|(session, _)| session.go_on()) {
                    Some(Err(reason)) => {
                        say(&Answer::Failed { reason });
                        now = None;
                    }
                    Some(Ok(())) => say(&Answer::GoesOn),
                    None => {}
                },
                Some(Order::Stop) => {
                    if let Some((session, clicks)) = &mut now {
                        *clicks = None;
                        session.stop();
                    }
                }
                Some(Order::Start(_)) | None => {}
            }
            let mut over = false;
            for news in now.as_mut().map(|(session, _)| session.watch()).unwrap_or_default() {
                over |= matches!(news, News::Recorded(_) | News::Failed(_));
                let answer = match news {
                    News::Progress { seconds, bytes, dropped } => {
                        Answer::Progress { seconds, bytes, lost: dropped }
                    }
                    News::Silent(text) => Answer::Silent { text },
                    News::Paused => Answer::Paused,
                    News::Recorded(file) => Answer::Recorded { path: file.to_string_lossy().into() },
                    News::Failed(reason) => Answer::Failed { reason },
                };
                // (Not the same ten times a second.)
                if last.as_ref() != Some(&answer) {
                    say(&answer);
                    last = Some(answer);
                }
            }
            if over {
                now = None;
            }
            if alone && now.is_none() {
                return;
            }
        }
    }
}
