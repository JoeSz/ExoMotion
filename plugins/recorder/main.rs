//! The recorder of ExoMotion, a program of its own: it goes on when the window or the player has a problem, and when ExoMotion ends
//! it finishes the file first. It is told what to do in messages (docs/plugins.md, "A recorder").
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/area.rs")]
mod area;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/camera.rs")]
mod camera;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/clicks.rs")]
mod clicks;
#[cfg(any(windows, target_os = "linux"))]
mod last_minutes;
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
mod plan;
#[cfg(target_os = "linux")]
#[path = "linux/portal.rs"]
mod portal;
#[cfg(any(windows, target_os = "linux"))]
mod recording;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/sound.rs")]
mod sound;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux/sources.rs")]
mod sources;
#[path = "../../src/talk.rs"]
mod talk;
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[path = "../../src/talk_recorder.rs"]
mod talk_recorder;

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    let reason = "only for Windows and Linux until now".into();
    println!("{}", talk::pack(&talk_recorder::Answer::Failed { reason }));
}

#[cfg(any(windows, target_os = "linux"))]
fn main() {
    work::work();
}

#[cfg(any(windows, target_os = "linux"))]
mod work {
    use crate::camera::{self, Camera};
    use crate::clicks::Clicks;
    use crate::last_minutes::{self, Keeper, Kept};
    use crate::plan::{Coder, Source, Way, Wishes};
    use crate::recording::{find_way, News, Session};
    use crate::talk_recorder::{self as told, Answer, Heard, Listed, Microphone, Order};
    use crate::{area, sound, sources, talk};
    use std::io::{BufRead, Write};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::time::Duration;

    fn say(answer: &Answer) {
        let mut output = std::io::stdout().lock();
        // (Nobody may listen any more: the recording is finished all the same.)
        let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
    }

    /// `None`: the screen of this area is not there any more.
    fn source(ffmpeg: &str, wanted: &told::Source) -> Option<Source> {
        Some(match *wanted {
            told::Source::Camera { ref id } => camera::source(Path::new(ffmpeg), id, (1920, 1080)),
            told::Source::Screen { handle, x, y, width, height } => {
                Source::Screen { handle: handle as u64, x, y, width, height }
            }
            told::Source::Window { handle, .. } => Source::Window { handle: handle as u64 },
            told::Source::Portal => Source::Portal,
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
                Source::Portal => told::Source::Portal,
                // (Only the user can choose one; the cameras are asked for by themselves.)
                Source::Area { .. } | Source::Camera { .. } | Source::Pipe { .. } => return None,
            };
            Some(Listed { name: found.name, source })
        };
        sources::screens().into_iter().chain(sources::windows(without)).filter_map(listed).collect()
    }

    /// Shows the camera, or only moves it when it is shown already.
    fn show_camera(now: &mut Option<Camera>, ffmpeg: &str, id: &str, inside: &told::Source) {
        let (told::Source::Screen { x, y, width, height, .. }
        | told::Source::Area { x, y, width, height, .. }) = *inside
        else {
            return;
        };
        let inside = [x, y, width, height];
        if let Some(camera) = now.as_ref().filter(|camera| camera.id == id) {
            return camera.place(inside);
        }
        // (First the old one: it may be the same camera under another name.)
        *now = None;
        match Camera::show(Path::new(ffmpeg), id, inside) {
            Ok(camera) => *now = Some(camera),
            Err(reason) => say(&Answer::NoCamera { reason }),
        }
    }

    /// What runs now: one of them.
    enum Work {
        Whole(Session),
        Last(Keeper),
    }

    fn start(order: told::Start) -> Result<(Work, Option<Clicks>), String> {
        let way = Way::from_name(&order.way).ok_or_else(|| format!("way: {}", order.way))?;
        let coder = Coder::from_name(&order.coder).ok_or_else(|| format!("coder: {}", order.coder))?;
        let wishes = Wishes {
            source: source(&order.ffmpeg, &order.source).ok_or("the screen is gone")?,
            pointer: order.pointer,
            fps: order.fps,
            quality: order.quality,
            tracks: Vec::new(),
            target: order.path.into(),
            pieces: false,
        };
        let from = |heard| match heard {
            Heard::Computer => sound::From::Computer,
            Heard::Program { process } => sound::From::Program(process),
            Heard::Microphone { id } => sound::From::Microphone(Some(id).filter(|id| !id.is_empty())),
        };
        let sounds = order.sounds.into_iter().map(|sound| (sound.name, from(sound.from))).collect();
        #[cfg(not(windows))]
        if wishes.source == Source::Portal && std::env::var_os("EXOMOTION_TEST_PORTAL").is_none() {
            // Waits until the user has chosen.
            crate::portal::open(wishes.pointer)?;
        }
        // (In the others the ring would not be seen.)
        let clicks = order.clicks && matches!(wishes.source, Source::Screen { .. } | Source::Area { .. });
        let (ffmpeg, how) = (Path::new(&order.ffmpeg), (way, coder));
        let work = match order.keep {
            0 => Work::Whole(Session::start(ffmpeg, how, wishes, sounds, order.mp4)?),
            minutes => Work::Last(Keeper::start(ffmpeg, how, wishes, sounds, (minutes, order.mp4))?),
        };
        Ok((work, if clicks { Clicks::show() } else { None }))
    }

    pub fn work() {
        #[cfg(windows)]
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
        std::thread::spawn(last_minutes::clean);
        let mut now: Option<(Work, Option<Clicks>)> = None;
        let mut last = None;
        let mut camera: Option<Camera> = None;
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
                Some(Order::Cameras { ffmpeg }) => {
                    let all = camera::all(Path::new(&ffmpeg)).into_iter();
                    let cameras = all.map(|(id, name)| told::Camera { id, name }).collect();
                    say(&Answer::Cameras { cameras });
                }
                Some(Order::ShowCamera { ffmpeg, id, inside }) => {
                    show_camera(&mut camera, &ffmpeg, &id, &inside);
                }
                Some(Order::HideCamera) => camera = None,
                Some(Order::SelectArea) => say(&area::choose().map_or(Answer::NoArea, |area| {
                    let area::Area { monitor, x, y, width, height } = area;
                    Answer::Area {
                        source: told::Source::Area { handle: monitor as i64, x, y, width, height },
                    }
                })),
                #[cfg(not(windows))]
                Some(Order::FindWay { source: told::Source::Portal, .. })
                    if crate::portal::is_there().is_err() =>
                {
                    let reason = crate::portal::is_there().err().unwrap_or_default();
                    say(&Answer::Failed { reason });
                }
                Some(Order::FindWay { ffmpeg, source: wanted }) => {
                    let found =
                        source(&ffmpeg, &wanted).and_then(|source| find_way(Path::new(&ffmpeg), &source));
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
                    if let Some((Work::Whole(session), _)) = &mut now {
                        session.pause();
                    }
                }
                Some(Order::GoOn) => {
                    if let Some((Work::Whole(session), _)) = &mut now {
                        match session.go_on() {
                            Ok(()) => say(&Answer::GoesOn),
                            Err(reason) => {
                                say(&Answer::Failed { reason });
                                now = None;
                            }
                        }
                    }
                }
                Some(Order::Save { path }) => {
                    if let Some((Work::Last(keeper), _)) = &mut now {
                        keeper.save(Path::new(&path));
                    }
                }
                Some(Order::Stop) => {
                    if let Some((work, clicks)) = &mut now {
                        *clicks = None;
                        match work {
                            Work::Whole(session) => session.stop(),
                            Work::Last(keeper) => keeper.stop(),
                        }
                    }
                }
                Some(Order::Start(_)) | None => {}
            }
            if let Some(reason) = camera.as_ref().and_then(Camera::over) {
                camera = None;
                say(&Answer::NoCamera { reason });
            }
            let mut over = false;
            let all = match &mut now {
                Some((Work::Whole(session), _)) => session.watch().into_iter().map(Kept::News).collect(),
                Some((Work::Last(keeper), _)) => keeper.watch(),
                None => Vec::new(),
            };
            for news in all {
                over |= matches!(news, Kept::News(News::Recorded(_) | News::Failed(_)) | Kept::Ended);
                let path = |file: PathBuf| file.to_string_lossy().into_owned();
                let answer = match news {
                    Kept::News(News::Progress { seconds, bytes, dropped }) => {
                        Answer::Progress { seconds, bytes, lost: dropped }
                    }
                    Kept::News(News::Silent(text)) => Answer::Silent { text },
                    Kept::News(News::Paused) => Answer::Paused,
                    Kept::News(News::Recorded(file)) => Answer::Recorded { path: path(file) },
                    Kept::News(News::Failed(reason)) => Answer::Failed { reason },
                    Kept::Saved(file) => Answer::Saved { path: path(file) },
                    Kept::NotSaved(reason) => Answer::NotSaved { reason },
                    Kept::Ended => Answer::Ended,
                };
                // (Not the same ten times a second.)
                if last.as_ref() != Some(&answer) {
                    say(&answer);
                    last = Some(answer);
                }
            }
            if over {
                now = None;
                #[cfg(not(windows))]
                crate::portal::close();
            }
            if alone && now.is_none() {
                return;
            }
        }
    }
}
