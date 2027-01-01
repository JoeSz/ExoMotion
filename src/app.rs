//! Connects the window with the player.
mod about;
mod bar;
mod cast;
mod cutter;
mod hdr;
mod list;
mod media;
mod options;
mod panels;
mod plugins;
#[cfg(any(windows, target_os = "linux"))]
mod recorder;
mod remote;
mod setup;
mod skins;
mod storage;
mod subtitle_search;
mod system;
mod tray;
mod watching;
mod web;

use crate::files::{is_one_of, Recent, SOUND, SUBTITLES};
use crate::info::info;
use crate::keys::{self, Keys, Wish};
use crate::media_keys::{MediaKeys, Order};
use crate::memory::{self, Memory};
use crate::picture::{self, Area};
use crate::player::{self, clock, name, seconds, Player, State, DELAY, LOUDER};
use crate::playlist::Playlist;
use crate::preview::Previews;
use crate::settings::{self, Settings};
use crate::sound::{Bands, Sound};
use crate::subtitles::InTime;
use crate::tracks::Kind;
use crate::wheel::Wheel;
use crate::{Act, Counters, Entry, MainWindow, Words};
use options::Options;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
pub use system::AGAIN;
use watching::Watching;

struct App {
    window: slint::Weak<MainWindow>,
    /// The window was closed, and the program is only an icon beside the clock.
    away: Cell<bool>,
    /// So long it is written in the picture where one is.
    place_until: Cell<Option<Instant>>,
    /// Then it is not the place in the film but the volume.
    tells_volume: Cell<bool>,
    /// What mpv has been told about the place of the subtitles.
    subtitle_place: Cell<Option<(i32, f64)>>,
    /// The time at the upper right, when src/painter.rs writes it, and how far it stays from the edges, in a picture that is 720 high.
    clock: RefCell<Option<String>>,
    clock_at: Cell<(f64, f64)>,
    /// The wheel over the picture.
    wheel: RefCell<Wheel>,
    /// The window with the information about the file, once it was opened.
    media: RefCell<Option<media::Shown>>,
    /// Whether the place beside the clock is dark, and when that was asked.
    tray_dark: Cell<(bool, Instant)>,
    /// The list before something was taken out of it, and what it was afterwards.
    list_before: RefCell<Option<(Playlist, Vec<u64>)>>,
    player: Arc<Player>,
    /// Where the last file was, for the file dialog.
    folder: RefCell<Option<PathBuf>>,
    settings: RefCell<Settings>,
    /// What the window shows now: its lists are only made anew when something is different.
    seen: RefCell<Option<State>>,
    keys: RefCell<Keys>,
    /// The settings window, once it was opened.
    options: RefCell<Option<Options>>,
    /// `None`: this desktop has none.
    media_keys: RefCell<Option<MediaKeys>>,
    orders: Receiver<Order>,
    list: RefCell<Playlist>,
    recent: RefCell<Recent>,
    /// The files beside the one that was opened are being looked for.
    looking: RefCell<Option<Receiver<Vec<String>>>>,
    /// The file of now came by itself, after another one.
    by_itself: Cell<bool>,
    /// So many files one after the other could not be played.
    failed: Cell<usize>,
    /// `None`: its file cannot be opened; then nothing is remembered.
    memory: Option<Memory>,
    watching: RefCell<Watching>,
    /// Nothing is remembered for now.
    private: Cell<bool>,
    /// The equalizer in the panel; always the same model, its sliders stay.
    bands: Rc<VecModel<i32>>,
    /// The sound as it was wanted a moment ago.
    sound_before: RefCell<(Sound, Bands)>,
    in_time: RefCell<InTime>,
    /// Once the mouse was over the slider.
    previews: RefCell<Option<Previews>>,
    search: RefCell<web::Search>,
    /// A video is being saved.
    saving: RefCell<Option<web::Saving>>,
    /// Since then nothing is seen, because something is being opened or loaded.
    waiting_since: Cell<Option<Instant>>,
    plugins: plugins::Plugins,
    cutter: cutter::Cutter,
    cast: cast::Cast,
    remote: remote::Remote,
    /// The buttons that are shown now.
    bar: RefCell<Vec<String>>,
    /// The same for the other layouts.
    places: RefCell<crate::toolbar::Places>,
    icon_places: RefCell<crate::toolbar::Places>,
    tray: RefCell<Option<crate::ExoTrayIcon>>,
    hdr: hdr::Hdr,
    /// So many files were opened when the last message of the desktop was thought about.
    told_loads: Cell<usize>,
    #[cfg(any(windows, target_os = "linux"))]
    recorder: recorder::Recorder,
}

/// Full screen, or back. (The window has to be asked itself, as in ExoImageViewer.)
fn fill_monitor(window: &MainWindow, full: bool) {
    window.set_full(full);
    window.window().set_fullscreen(full);
}

/// What does its work also while mpv is missing.
fn goes_without_mpv(what: Act) -> bool {
    matches!(
        what,
        Act::Settings
            | Act::Plugins
            | Act::StopPlugin
            | Act::Recorder
            | Act::Convert
            | Act::About
            | Act::Guide
            | Act::MenuBar
            | Act::IconBar
            | Act::ShowList
            | Act::WithFolder
            | Act::Shuffle
            | Act::Repeat
            | Act::ClearRecent
            | Act::Private
            | Act::OnlyVideo
            | Act::FullScreen
            | Act::Leave
            | Act::Boss
            | Act::Quit
    )
}

impl App {
    fn act(self: &Rc<App>, what: Act) {
        let Some(window) = self.window.upgrade() else { return };
        if !self.player.is_usable() && !goes_without_mpv(what) {
            return;
        }
        let (player, words) = (&self.player, window.global::<Words>());
        match what {
            // (The question cannot be answered by mistake: Space was perhaps pressed before it was seen.)
            Act::Toggle if self.is_asking() => window.invoke_nudge(),
            Act::Toggle => self.toggle(),
            Act::OldPlace => self.go_to_old_place(),
            Act::ShowTime => {
                let left = f64::from(window.get_duration() - window.get_position());
                let times = window.get_times();
                window.invoke_show_note(if window.get_duration() > 0.0 {
                    format!("{times}  (−{})", clock(left.max(0.0))).into()
                } else {
                    times
                });
            }
            Act::Combs => self.next_combs(&window),
            Act::Stop => {
                self.play_here(&window, false);
                self.end_watching();
                player.stop();
            }
            Act::Open => self.ask_for_files(&window, false),
            Act::AddFiles => self.ask_for_files(&window, true),
            Act::OpenFolder => self.ask_for_folder(),
            Act::Address | Act::PasteAddress => {
                // (They are needed in a moment, probably.)
                if self.search.borrow().found.is_none() {
                    self.look_for_tools();
                }
                window.set_paste_address(what == Act::PasteAddress);
                window.set_asking_address(true);
            }
            Act::SaveVideo => self.toggle_saving(&window),
            #[cfg(any(windows, target_os = "linux"))]
            Act::Recorder => self.show_recorder(),
            #[cfg(not(any(windows, target_os = "linux")))]
            Act::Recorder => {}
            Act::Plugins => self.show_settings_page("plugins"),
            Act::StopPlugin => {
                self.stop_plugin();
                self.stop_cutter();
            }
            Act::Cut => self.toggle_cutting(&window),
            Act::CutBegin => self.mark_cut(&window, true),
            Act::CutEnd => self.mark_cut(&window, false),
            Act::Convert => self.show_converter(),
            Act::Cast => {
                toggle_panel(&window, 4);
                if window.get_panel() == 4 {
                    self.look_for_devices(&window);
                }
            }
            Act::SaveList => self.ask_where_to_save(),
            Act::ClearList => self.clear_list(),
            Act::ClearRecent => self.clear_recent(),
            Act::NextFile => self.go_next(false),
            Act::PreviousFile => self.go_previous(),
            Act::Shuffle => self.toggle_shuffle(),
            Act::Repeat => self.next_repeat(),
            Act::ShowList => window.set_list_open(!window.get_list_open()),
            Act::WithFolder => {
                let on = !window.get_with_folder();
                window.set_with_folder(on);
                self.settings.borrow_mut().with_folder = on;
                self.tell_options();
            }
            Act::Back => self.jump(-10.0),
            Act::Forward => self.jump(10.0),
            Act::Louder => self.change_volume(LOUDER),
            Act::Quieter => self.change_volume(-LOUDER),
            Act::Mute => self.toggle_mute(),
            Act::Faster => player.change_speed(true),
            Act::Slower => player.change_speed(false),
            Act::NormalSpeed => player.set_speed(1.0),
            Act::OnlyVideo => {
                // In full screen the bars are gone anyway: there it means "back to the window with them".
                if window.get_full() {
                    fill_monitor(&window, false);
                    window.set_only_video(false);
                } else {
                    window.set_only_video(!window.get_only_video());
                }
            }
            Act::FullScreen => fill_monitor(&window, !window.get_full()),
            Act::Leave => {
                if window.get_panel() != 0 {
                    window.set_panel(0);
                } else if window.get_info_open() {
                    window.set_info_open(false);
                } else if window.get_full() {
                    fill_monitor(&window, false);
                } else {
                    window.set_only_video(false);
                }
            }
            Act::Settings => self.show_settings(),
            Act::Guide => self.show_guide(),
            Act::MenuBar | Act::IconBar => self.toggle_bar(&window, what == Act::MenuBar),
            Act::About => self.show_about(),
            Act::Boss => {
                self.set_playing(false);
                player.pause();
                fill_monitor(&window, false);
                window.window().set_minimized(true);
                // (After `wake`, which the window calls when full screen ends.)
                let weak = self.window.clone();
                slint::Timer::single_shot(Duration::from_millis(60), move || {
                    if let Some(window) = weak.upgrade() {
                        window.set_hidden_name(true);
                    }
                });
            }
            Act::Quit => {
                if self.may_close() {
                    let _ = slint::quit_event_loop();
                }
            }
            Act::NextVideo => {
                let state = player.state();
                let all: Vec<_> = state.tracks.iter().filter(|track| track.is(Kind::Video)).collect();
                let now = all.iter().position(|track| track.is_main()).map_or(0, |at| at + 1);
                if let (Some(next), true) = (all.get(now % all.len().max(1)), all.len() > 1) {
                    self.pick_video(&next.id.to_string());
                    window.invoke_show_note(words.invoke_video_track(next.name().into()));
                }
            }
            Act::Improve => self.next_improve(&window),
            Act::NextAudio => {
                self.chose_track(Kind::Audio);
                if let Some(name) = player.next_track(Kind::Audio) {
                    window.invoke_show_note(words.invoke_audio(name.into()));
                }
            }
            Act::NextSubtitle => {
                self.chose_track(Kind::Subtitle);
                let note = match player.next_track(Kind::Subtitle) {
                    Some(name) => words.invoke_subtitle(name.into()),
                    None => words.invoke_no_subtitles(),
                };
                window.invoke_show_note(note);
            }
            Act::ToggleSubtitles => {
                if player.state().chosen(Kind::Subtitle).is_some() && !player.toggle_subtitles() {
                    window.invoke_show_note(words.invoke_no_subtitles());
                }
            }
            Act::AudioEarlier => self.delay(&window, Kind::Audio, Some(-DELAY)),
            Act::AudioLater => self.delay(&window, Kind::Audio, Some(DELAY)),
            Act::AudioInTime => self.delay(&window, Kind::Audio, None),
            Act::SubtitleEarlier => self.delay(&window, Kind::Subtitle, Some(-DELAY)),
            Act::SubtitleLater => self.delay(&window, Kind::Subtitle, Some(DELAY)),
            Act::SubtitleInTime => self.delay(&window, Kind::Subtitle, None),
            Act::AddAudio => self.ask_for_track(&window, Kind::Audio),
            Act::FindSubtitles => self.find_subtitles(),
            Act::AddSubtitle => self.ask_for_track(&window, Kind::Subtitle),
            Act::Passthrough => {
                let on = !window.get_passthrough();
                window.set_passthrough(on);
                self.settings.borrow_mut().passthrough = on;
                self.tell_options();
                player.set_passthrough(on);
            }
            Act::Encode => {
                let on = !window.get_encode();
                window.set_encode(on);
                self.settings.borrow_mut().encode = on;
                self.tell_options();
                player.set_encode(on);
            }
            Act::FrameForward => player.step(true),
            Act::FrameBack => player.step(false),
            Act::NextChapter => {
                player.change_chapter(1);
                self.show_place();
            }
            Act::PreviousChapter => {
                player.change_chapter(-1);
                self.show_place();
            }
            Act::AskTime => window.set_asking_time(player.state().file.is_some()),
            Act::Information => window.set_info_open(!window.get_info_open()),
            Act::NextAspect => self.next_ratio(&window, false),
            Act::NextCrop => self.next_ratio(&window, true),
            Act::MediaInformation => self.show_media(&window, false),
            Act::CodecInformation => self.show_media(&window, true),
            Act::NextFit => self.next_fit(&window),
            Act::BlackBars => self.toggle_bars(&window, &player.state()),
            Act::ZoomIn => self.zoom(&window, Some(true)),
            Act::ZoomOut => self.zoom(&window, Some(false)),
            Act::ZoomNormal => self.zoom(&window, None),
            Act::TurnRight => self.change_look(|look| look.turn_by(90)),
            Act::TurnLeft => self.change_look(|look| look.turn_by(-90)),
            Act::Mirror => self.change_look(|look| look.mirror = !look.mirror),
            Act::Flip => self.change_look(|look| look.flip = !look.flip),
            Act::SwapEyes => self.change_look(|look| look.swap_eyes = !look.swap_eyes),
            Act::Picture => toggle_panel(&window, 1),
            Act::Sound => toggle_panel(&window, 2),
            Act::SubtitleLook => {
                toggle_panel(&window, 3);
                self.offer_fonts(&window);
            }
            Act::BarLook => toggle_panel(&window, 5),
            Act::Dock => self.change_controls(|controls| controls.docked = !controls.docked),
            Act::Level => self.toggle_level(&window),
            Act::Headphones => {
                let on = !self.settings.borrow().headphones;
                self.settings.borrow_mut().headphones = on;
                self.settings.borrow().save();
                window.set_headphones(on);
                player.set_headphones(on);
                window.invoke_show_note(words.invoke_headphones(on));
            }
            Act::HeardNow => self.mark(&window, true),
            Act::ReadNow => self.mark(&window, false),
            Act::SavePicture => self.save_picture(&window, &player.state(), false),
            Act::ShowPicture => self.save_picture(&window, &player.state(), true),
            Act::Part => self.step_loop(&window, &player.state()),
            Act::Bookmark => self.toggle_bookmark(&window),
            Act::Private => {
                self.private.set(!self.private.get());
                window.set_private(self.private.get());
                window.invoke_show_note(words.invoke_private(self.private.get()));
            }
            Act::Forget => self.forget(false),
        }
        self.refresh();
    }

    fn change_volume(&self, by: f64) {
        if let Some((_, _, volume, _)) = self.cast_state() {
            self.set_volume(volume + by);
        } else if self.player.state().untouched_sound() {
            if let Some(window) = self.window.upgrade() {
                window.invoke_show_note(window.global::<Words>().invoke_at_amplifier());
            }
        } else {
            self.player.change_volume(by);
            self.show_volume();
        }
    }

    fn delay(&self, window: &MainWindow, kind: Kind, by: Option<f64>) {
        let words = window.global::<Words>();
        let delay = (self.player.change_delay(kind, by) * 1000.0).round() as i32;
        let ms = delay.abs();
        window.invoke_show_note(match (kind, delay.signum()) {
            (Kind::Audio, 1) => words.invoke_audio_delay(ms),
            (Kind::Audio, -1) => words.invoke_audio_ahead(ms),
            (Kind::Audio, _) => words.invoke_audio_in_time(),
            (Kind::Subtitle, 1) => words.invoke_subtitle_delay(ms),
            (Kind::Subtitle, -1) => words.invoke_subtitle_ahead(ms),
            (Kind::Subtitle, _) => words.invoke_subtitle_in_time(),
            // (Everything else is in time with the picture.)
            (Kind::Video, _) => return,
        });
    }

    /// Asks for a file with sound or subtitles for the video that is open.
    fn ask_for_track(self: &Rc<App>, window: &MainWindow, kind: Kind) {
        let words = window.global::<Words>();
        let (name, endings) = match kind {
            Kind::Audio => (words.invoke_audio_files(), &SOUND[..]),
            Kind::Subtitle => (words.invoke_subtitle_files(), &SUBTITLES[..]),
            Kind::Video => return,
        };
        let mut dialog = rfd::AsyncFileDialog::new()
            .add_filter(name, endings)
            .add_filter(words.invoke_all_files(), &["*"]);
        if let Some(folder) = &*self.folder.borrow() {
            dialog = dialog.set_directory(folder);
        }
        let app = self.clone();
        later(async move {
            if let Some(file) = dialog.pick_file().await {
                app.chose_track(kind);
                app.player.add(kind, &file.path().to_string_lossy());
            }
        });
    }

    /// Subtitles that are dropped on a video belong to it. `add`: dropped on the list.
    fn take_dropped(&self, files: Vec<String>, add: bool) {
        let (subtitles, others): (Vec<String>, Vec<String>) =
            files.into_iter().partition(|file| is_one_of(file, &SUBTITLES));
        if others.is_empty() && self.player.state().file.is_some() {
            self.chose_track(Kind::Subtitle);
            subtitles.iter().for_each(|file| self.player.add(Kind::Subtitle, file));
        } else if add {
            self.add_to_list(others);
        } else {
            self.open(others);
        }
    }

    /// Shows the state of the player.
    fn refresh(&self) {
        self.look_for_folder();
        self.take_orders();
        let Some(window) = self.window.upgrade() else { return };
        let state = self.player.state();
        window.set_loaded(state.file.is_some());
        window.set_playing(state.file.is_some() && !state.paused && !state.ended);
        window.set_muted(state.muted);
        window.set_duration(state.duration as f32);
        window.set_volume(state.volume as f32);
        let dragging = window.get_dragging() || self.hdr.holds_position();
        if !dragging {
            window.set_position(state.position as f32);
        }
        let position = if dragging { f64::from(window.get_position()) } else { state.position };
        let known = state.file.is_some();
        window.set_time_now(if known { clock(position).into() } else { SharedString::new() });
        let whole = known && state.duration > 0.0;
        window.set_time_whole(if whole { clock(state.duration).into() } else { SharedString::new() });
        window.set_times(match (state.file.is_some(), state.duration > 0.0) {
            (false, _) => SharedString::new(),
            (true, false) => clock(position).into(),
            (true, true) => format!("{} / {}", clock(position), clock(state.duration)).into(),
        });
        let set = |name: &str| !matches!(state.detail(name), "" | "no");
        let part = i32::from(set("ab-loop-a")) + i32::from(set("ab-loop-b"));
        window.set_part(part);
        // (So wide the times may become: nothing beside them moves every second.)
        let counters = window.global::<Counters>();
        let longest = clock(state.duration.max(position));
        counters.set_before(["", "A…  ", "A-B  "][part as usize].into());
        counters.set_room_now(widest(&longest).into());
        counters.set_room_both(
            widest(&if state.duration > 0.0 { format!("{longest} / {longest}") } else { longest }).into(),
        );
        self.write_place(&state, position);
        self.place_subtitles(&window, &state);
        self.watch_media(&window, &state);
        self.watch(&window, &state);
        self.fit_sound();
        self.watch_web(&window, &state);
        self.fit_bar(&window);
        self.watch_tray(&window, &state);
        // The desktop can end it, too.
        if window.get_full() != window.window().is_fullscreen() {
            window.set_full(window.window().is_fullscreen());
        }
        self.watch_hdr(&window, &state);
        let normal = (state.speed - 1.0).abs() < 0.001;
        window.set_speed(if normal { SharedString::new() } else { format!("{}×", state.speed).into() });
        window.set_file_name(if state.file.is_some() { state.title().into() } else { SharedString::new() });
        window.set_on_web(state.file.as_deref().is_some_and(crate::web::is_address));
        window.set_on_stream(self.saves_a_stream(&state));
        let message = state.error.map(|reason| {
            let last = self.player.last().unwrap_or_default();
            let text = window.global::<Words>().invoke_cannot_play(name(&last).into(), reason.into());
            let hint = self.hint(&window, &last);
            SharedString::from(if hint.is_empty() { text.to_string() } else { format!("{text}\n\n{hint}") })
        });
        // (Without mpv it says that, and how much of it is loaded: src/app/system.rs.)
        if self.player.is_usable() {
            window.set_message(message.unwrap_or_default());
        }
        self.show_lists(&window);
    }

    /// The menus and the panel with the information: only what is different from what is seen.
    fn show_lists(&self, window: &MainWindow) {
        let state = self.player.state();
        let mut seen = self.seen.borrow_mut();
        let old = seen.get_or_insert_with(State::default);
        let entries = |list: Vec<Entry>| ModelRc::new(VecModel::from(list));
        if old.tracks != state.tracks {
            let of = |kind| {
                let tracks = state.tracks.iter().filter(|track| track.is(kind));
                let entry = |track: &crate::tracks::Track| Entry {
                    name: track.name().into(),
                    id: track.id.to_string().into(),
                    chosen: track.is_main(),
                };
                entries(tracks.map(entry).collect())
            };
            window.set_video_tracks(of(Kind::Video));
            window.set_audio_tracks(of(Kind::Audio));
            window.set_subtitle_tracks(of(Kind::Subtitle));
            // (The same ones twice are not possible.)
            let subtitles = state.tracks.iter().filter(|track| track.is(Kind::Subtitle) && !track.is_main());
            let second = |track: &crate::tracks::Track| Entry {
                name: track.name().into(),
                id: track.id.to_string().into(),
                chosen: track.is_second(),
            };
            window.set_second_subtitles(entries(subtitles.map(second).collect()));
            window.set_has_second(state.tracks.iter().any(crate::tracks::Track::is_second));
            window.set_has_subtitle(state.chosen(Kind::Subtitle).is_some());
        }
        if (&old.outputs, &old.output) != (&state.outputs, &state.output) {
            let (first, more) = crate::tracks::offered(&state.outputs, &state.output);
            let entry = |(id, name): crate::tracks::Offered| Entry {
                chosen: id == state.output,
                name: name.into(),
                id: id.into(),
            };
            window.set_outputs(entries(first.into_iter().map(entry).collect()));
            window.set_more_outputs(entries(more.into_iter().map(entry).collect()));
            window.set_output_by_itself(matches!(state.output.as_str(), "" | "auto"));
        }
        if (&old.chapters, old.chapter) != (&state.chapters, state.chapter) {
            let entry = |(at, chapter): (usize, &crate::tracks::Chapter)| Entry {
                name: chapter.name(at).into(),
                id: at.to_string().into(),
                chosen: state.chapter == Some(at),
            };
            window.set_chapters(entries(state.chapters.iter().enumerate().map(entry).collect()));
        }
        window.set_untouched(state.untouched_sound());
        self.tell_desktop(window, &state);
        let music = state.is_music();
        window.set_music(music);
        if music {
            window.set_cover(state.has_cover());
            let title = state.detail("metadata/by-key/title");
            let file = state.file.as_deref().map(name).unwrap_or_default();
            window.set_music_title(if title.is_empty() { file.as_str() } else { title }.into());
            let of = [state.detail("metadata/by-key/artist"), state.detail("metadata/by-key/album")];
            window.set_music_of(
                of.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" – ").into(),
            );
        }
        let (ended, failed) = (state.ended && !old.ended, state.failures != old.failures);
        // (The side panel tells what kind of video it is.)
        if window.get_info_open() || window.get_layout() == 5 {
            window.set_info(info(&state));
        }
        *old = state;
        drop(seen);
        if ended {
            self.at_end(music);
        } else if failed {
            self.at_failure();
        }
    }

    /// It was jumped somewhere: for a moment the picture tells where that is.
    fn show_place(&self) {
        self.tells_volume.set(false);
        self.place_until.set(Some(Instant::now() + Duration::from_millis(1600)));
    }

    /// The volume was changed: the picture tells it at the same place. (The owner, 2027-01-01: as in VLC.)
    fn show_volume(&self) {
        // (What goes to an amplifier as it is has no volume here.)
        if !self.player.state().untouched_sound() {
            self.tells_volume.set(true);
            self.place_until.set(Some(Instant::now() + Duration::from_millis(1600)));
        }
    }

    /// Ten times a second. (Music has no picture, and another device its own.)
    fn write_place(&self, state: &State, position: f64) {
        if !self.place_until.get().is_some_and(|until| until > Instant::now()) {
            self.clock.take();
            return self.place_until.set(None);
        }
        if state.file.is_some() && !state.is_music() && self.cast_state().is_none() {
            let text = match self.window.upgrade().filter(|_| self.tells_volume.get()) {
                Some(window) => {
                    let percent = state.volume.round() as i32;
                    window.global::<Words>().invoke_volume(percent, state.muted).to_string()
                }
                None => player::place(position, state.duration),
            };
            if self.settings.borrow().subtitle_look.on_box {
                self.clock.replace(Some(text));
            } else {
                self.clock.take();
                self.player.write_in_picture(&text);
            }
        }
    }

    /// Tells the picture where it belongs.
    fn place(&self) {
        let Some(window) = self.window.upgrade() else { return };
        let area = area(&window);
        // What is written at the upper right does not lie behind a bar. (On Linux mpv draws only where the picture is. In mpv 720 is the height of all of it.)
        let (above, beside, whole) = if cfg!(target_os = "linux") {
            (0.0, 0.0, window.get_picture_height())
        } else {
            (area.y, area.window_width - area.width, area.window_height)
        };
        let buttons = if matches!(window.get_layout(), 4 | 7) { 56.0 } else { 0.0 };
        let mpv = |length: f32| length * 720.0 / whole.max(1.0);
        let down = (18.0 + mpv(above + buttons)).clamp(0.0, 600.0).round();
        let left = (20.0 + mpv(beside)).clamp(0.0, 300.0).round();
        self.player.mpv().set("osd-margin-y", &down.to_string());
        self.player.mpv().set("osd-margin-x", &left.to_string());
        self.clock_at.set((f64::from(left), f64::from(down)));
        picture::place(&self.player, area);
        self.place_subtitles(&window, &self.player.state());
    }
}

/// Where the picture belongs in the window.
fn area(window: &MainWindow) -> Area {
    let (size, scale) = (window.window().size(), window.window().scale_factor());
    let (width, height) = (size.width as f32 / scale, size.height as f32 / scale);
    // The menu bar lies above what the .slint file knows of.
    let menu = (height - window.get_content_height()).max(0.0);
    Area {
        y: menu + window.get_picture_y(),
        width: window.get_picture_width(),
        height: window.get_picture_height(),
        window_width: width,
        window_height: height,
    }
}

/// Three lines with the digits that are wide in one font or another.
fn widest(time: &str) -> String {
    let with = |digit: &str| time.replace(|one: char| one.is_ascii_digit(), digit);
    [with("0"), with("4"), with("8")].join("\n")
}

/// Only one of the panels is open.
fn toggle_panel(window: &MainWindow, number: i32) {
    window.set_panel(if window.get_panel() == number { 0 } else { number });
}

/// Something that waits for an answer of the user, such as a file dialog; the window goes on meanwhile.
fn later(what: impl std::future::Future<Output = ()> + 'static) {
    if let Err(err) = slint::spawn_local(what) {
        eprintln!("exomotion: {err}");
    }
}

pub fn run(
    files: Vec<String>,
    settings: Settings,
    send: Sender<Order>,
    orders: Receiver<Order>,
) -> Result<(), String> {
    picture::prepare()?;
    let window = MainWindow::new().map_err(|err| err.to_string())?;
    picture::numbers_for_mpv();
    let changed_keys = settings.keys.clone();
    options::use_language_and_colours(&window, &settings);
    window.set_only_video(settings.only_video);
    window.set_volume(settings.volume as f32);
    window.set_passthrough(settings.passthrough);
    window.set_encode(settings.encode);
    let player = Player::start(&settings, options::language(&window)).unwrap_or_else(|err| {
        eprintln!("exomotion: mpv: {err}");
        Player::without_mpv(&settings, options::language(&window))
    });
    picture::attach(&window, &player)?;
    let app = Rc::new(App {
        window: window.as_weak(),
        away: Cell::new(false),
        place_until: Cell::default(),
        tells_volume: Cell::default(),
        subtitle_place: Cell::default(),
        wheel: RefCell::default(),
        clock: RefCell::default(),
        clock_at: Cell::default(),
        media: RefCell::default(),
        tray_dark: Cell::new((false, Instant::now())),
        list_before: RefCell::default(),
        player: player.clone(),
        folder: RefCell::default(),
        settings: RefCell::new(settings),
        seen: RefCell::default(),
        keys: RefCell::new(Keys::new(changed_keys)),
        options: RefCell::default(),
        media_keys: RefCell::default(),
        orders,
        list: RefCell::default(),
        recent: RefCell::new(Recent::load(settings::data("recent.txt"))),
        looking: RefCell::default(),
        by_itself: Cell::default(),
        failed: Cell::default(),
        memory: match Memory::open(memory::place().as_deref()) {
            Ok(memory) => Some(memory),
            Err(err) => {
                eprintln!("exomotion: memory: {err}");
                None
            }
        },
        watching: RefCell::default(),
        private: Cell::default(),
        bands: Rc::new(VecModel::from(Bands::default().to_vec())),
        sound_before: RefCell::default(),
        in_time: RefCell::default(),
        previews: RefCell::default(),
        search: RefCell::default(),
        saving: RefCell::default(),
        waiting_since: Cell::default(),
        plugins: plugins::Plugins::default(),
        cutter: cutter::Cutter::default(),
        cast: cast::Cast::default(),
        remote: remote::Remote::default(),
        bar: RefCell::default(),
        places: RefCell::default(),
        icon_places: RefCell::default(),
        tray: RefCell::default(),
        hdr: hdr::Hdr::default(),
        told_loads: Cell::new(0),
        #[cfg(any(windows, target_os = "linux"))]
        recorder: recorder::Recorder::default(),
    });
    {
        let settings = app.settings.borrow();
        let mut list = app.list.borrow_mut();
        list.repeat = settings.repeat;
        list.set_shuffled(settings.shuffle);
        window.set_with_folder(settings.with_folder);
        window.set_list_open(settings.list_open);
    }
    window.set_bands(app.bands.clone().into());
    app.watching.borrow_mut().sound = app.settings.borrow().sound.clone();
    app.show_sound(&window);
    app.show_subtitle_look(&window);
    app.show_controls(&window);
    app.show_list();
    app.show_recent();
    if player.is_usable() {
        app.open(files);
    } else {
        app.without_mpv(&window, files);
    }

    let on = app.clone();
    window.on_act(move |what| on.act(what));
    let on = app.clone();
    window.on_key(move |text, control, shift, alt| {
        let name = keys::name(&text, control, shift, alt);
        // (For trials: what arrives here, in the log of mpv.)
        if std::env::var_os("EXOMOTION_TELL_KEYS").is_some() {
            let told = format!("KEY {text:?} control {control} shift {shift} alt {alt} is {name:?}");
            on.player.mpv().command(&["print-text", &told]);
        }
        // (The keys may be changed by what they do: the settings window.)
        let wish = name.and_then(|name| on.keys.borrow().find(&name)).map(|command| command.wish);
        match wish {
            Some(Wish::Act(what)) => on.act(what),
            Some(Wish::Jump(seconds)) => on.jump(seconds),
            None => return false,
        }
        true
    });
    let behind_title = |in_menu| {
        let (on, weak) = (app.clone(), window.as_weak());
        move |id: SharedString, _version| {
            let language = weak.upgrade().map(|window| options::language(&window)).unwrap_or_default();
            options::behind_title(&on.keys.borrow(), &id, &language, in_menu).into()
        }
    };
    window.global::<crate::Keys>().on_of(behind_title(true));
    window.global::<crate::Keys>().on_beside(behind_title(false));
    app.show_keys();
    let on = app.clone();
    // (Another device only jumps when the slider is let go.)
    window.on_drag(move |to| {
        if on.cast_state().is_none() {
            on.player.drag(f64::from(to));
            on.show_place();
        }
    });
    let on = app.clone();
    window.on_go_to(move |to| on.go_to(f64::from(to)));
    let on = app.clone();
    window.on_set_volume(move |to| on.set_volume(f64::from(to)));
    let on = app.clone();
    window.on_wheel(move |by, zooms| {
        let steps = on.wheel.borrow_mut().turned(by);
        if zooms {
            for _ in 0..steps.abs() {
                on.act(if steps > 0 { Act::ZoomIn } else { Act::ZoomOut });
            }
        } else if steps != 0 {
            on.change_volume(LOUDER * f64::from(steps));
            on.refresh();
        }
    });
    let on = app.clone();
    window.on_controls_changed(move |values| on.take_controls(&values));
    let on = app.clone();
    window.on_controls_settings(move || on.show_settings_page("buttons"));
    let on = app.clone();
    window.on_subtitle_settings(move || on.show_settings_page("subtitle-page"));
    let on = app.clone();
    window.on_dropped(move |data, add| {
        let files = data.file_paths().map(|paths| list::texts(paths.map(|path| path.to_path_buf())));
        let files = files.unwrap_or_default();
        let link = data.plain_text().ok().filter(|_| files.is_empty());
        match link.and_then(|text| crate::web::address(text.lines().next().unwrap_or_default())) {
            Some(link) if add => on.add_to_list(vec![link]),
            Some(link) => on.open(vec![link]),
            None => on.take_dropped(files, add),
        }
    });
    let on = app.clone();
    window.on_list_play(move |id| on.play_item(&id));
    let on = app.clone();
    window.on_list_remove(move |id| on.remove_item(&id));
    let on = app.clone();
    window.on_list_move(move |id, place| on.move_item(&id, place));
    let (on, weak) = (app.clone(), window.as_weak());
    let on_font = app.clone();
    window.on_usual_font_found(move || {
        // (Copied first: it is written into the settings again.)
        let look = on_font.settings.borrow().subtitle_look.clone();
        if look.font.trim().is_empty() {
            on_font.use_subtitle_look(look);
        }
    });
    let usual = window.as_weak();
    std::thread::spawn(move || {
        crate::fonts::usual();
        let _ = usual.upgrade_in_event_loop(|window| window.invoke_usual_font_found());
    });
    window.on_fonts_found(move || {
        if let Some(window) = weak.upgrade() {
            on.offer_fonts(&window);
        }
    });
    let on = app.clone();
    window.on_toast_done(move || on.take_list_back());
    let on = app.clone();
    window.on_list_searched(move || on.show_list());
    let on = app.clone();
    window.on_open_recent(move |file| on.open(vec![file.to_string()]));
    let on = app.clone();
    window.on_pick_video(move |id| on.pick_video(&id));
    let on = app.clone();
    window.on_pick_audio(move |id| {
        on.chose_track(Kind::Audio);
        on.player.set_track(Kind::Audio, &id);
    });
    let on = app.clone();
    window.on_pick_subtitle(move |id| {
        on.chose_track(Kind::Subtitle);
        on.player.set_track(Kind::Subtitle, &id);
    });
    let on = app.clone();
    window.on_run_plugin(move |number| on.run_plugin(number));
    let on = app.clone();
    window.on_typed_address(move |text| on.open_address(&text));
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_pick_quality(move |number| {
        if let Some(window) = weak.upgrade() {
            on.pick_quality(&window, number);
        }
    });
    app.show_quality(&window);
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_pick_device(move |id| {
        let Some(window) = weak.upgrade() else { return };
        match id.as_str() {
            "here" => on.play_here(&window, true),
            "look" => on.look_for_devices(&window),
            id => on.play_on(&window, id),
        }
    });
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_cut(move |what, number| {
        let Some(window) = weak.upgrade() else { return };
        match what.as_str() {
            "begin" => on.mark_cut(&window, true),
            "end" => on.mark_cut(&window, false),
            "play" => on.play_part(number),
            "remove" => on.remove_part(&window, number),
            "save" => on.save_cut(&window),
            "load" => on.load_ffmpeg_for_cutter(),
            _ => on.take_cut_wishes(&window),
        }
    });
    let on = app.clone();
    window.on_answer(move |go_on| on.answer(go_on));
    let on = app.clone();
    window.on_pick_bookmark(move |time| on.go_to(time.parse().unwrap_or_default()));
    let on = app.clone();
    window.on_pick_look(move |id| on.pick_look(&id));
    let on = app.clone();
    window.on_pan(move |x, y| on.pan(f64::from(x), f64::from(y)));
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_look_changed(move || {
        if let Some(window) = weak.upgrade() {
            on.take_look(&window.get_look());
        }
    });
    let on = app.clone();
    window.on_pick_second(move |id| on.pick_second(&id));
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_preview_at(move |at| {
        if let Some(window) = weak.upgrade() {
            on.preview_at(&window, f64::from(at));
        }
    });
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_sound_changed(move || {
        if let Some(window) = weak.upgrade() {
            on.take_sound(&window.get_sound());
        }
    });
    let on = app.clone();
    window.on_set_band(move |at, gain| on.set_band(at, gain));
    let on = app.clone();
    window.on_set_preset(move |number| on.set_preset(number));
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_sound_for_all(move || {
        on.make_sound_usual();
        if let Some(window) = weak.upgrade() {
            window.invoke_show_note(window.global::<Words>().invoke_usual_now());
        }
    });
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_subtitle_look_changed(move || {
        if let Some(window) = weak.upgrade() {
            on.take_subtitle_look(&window.get_subtitle_look());
        }
    });
    let on = app.clone();
    window.on_usual_look(move || on.usual_look());
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_look_for_all(move || {
        on.make_look_usual();
        if let Some(window) = weak.upgrade() {
            window.invoke_show_note(window.global::<Words>().invoke_usual_now());
        }
    });
    let on = app.clone();
    window.on_pick_output(move |id| {
        on.settings.borrow_mut().audio_device = if id == "auto" { String::new() } else { id.to_string() };
        on.player.set_output(&id);
    });
    let on = app.clone();
    window.on_pick_chapter(move |id| {
        on.player.set_chapter(id.parse().unwrap_or_default());
        on.show_place();
    });
    let on = app.clone();
    window.on_typed_time(move |text| {
        let to = seconds(&text);
        if let Some(to) = to {
            on.go_to(to);
        }
        to.is_some()
    });
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_own_window(move |words| {
        on.own_window_told(&words.split('\u{1f}').map(String::from).collect::<Vec<_>>());
    });
    app.player.on_own_window(Box::new(move |words| {
        let (weak, words) = (weak.clone(), words.join("\u{1f}"));
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                window.invoke_own_window(words.into());
            }
        });
    }));
    let on = app.clone();
    window.on_tools_changed(move |file| {
        on.search.borrow_mut().found = None;
        on.look_for_tools();
        if !file.is_empty() {
            on.open(vec![file.into()]);
        }
    });
    let on = app.clone();
    window.on_area_changed(move || on.place());
    let weak = window.as_weak();
    window.on_pointer_changed(move || {
        // (Not at once: it is told while the window works out something else.)
        let weak = weak.clone();
        slint::Timer::single_shot(Duration::ZERO, move || {
            // (The mouse may have left the picture: then nobody may say that it is still there.)
            if let Some(window) = weak.upgrade().filter(|window| window.get_over_picture_now()) {
                let position = slint::LogicalPosition::new(window.get_pointer_x(), window.get_pointer_y());
                window.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
            }
        });
    });
    let (on, weak) = (app.clone(), window.as_weak());
    window.on_covered_changed(move || {
        if let Some(window) = weak.upgrade() {
            on.place_subtitles(&window, &on.player.state());
        }
    });
    // Also when the settings or the recorder are still open: without the main window there is no program.
    let on = app.clone();
    window.window().on_close_requested(move || {
        if on.goes_beside_clock() {
            return slint::CloseRequestResponse::HideWindow;
        }
        if !on.may_close() {
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });

    let on = app.clone();
    let clockwork = slint::Timer::default();
    clockwork.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
        on.refresh();
        on.watch_taskbar();
        on.watch_plugins();
        on.watch_cutter();
        on.watch_cast();
        on.watch_remote();
        #[cfg(any(windows, target_os = "linux"))]
        on.watch_recorder();
    });
    app.offer_plugins();
    app.fit_subtitle_site(&window);
    app.fit_remote();
    app.watch_colours(&window);
    window.set_headphones(app.settings.borrow().headphones);
    app.player.set_evenly(app.settings.borrow().evenly);
    app.fit_bar(&window);
    let on = app.clone();
    window.on_choose_icons(move || on.choose_icons());
    app.fit_tray();
    // Once the window has its size.
    let on = app.clone();
    slint::Timer::single_shot(Duration::from_millis(1), move || on.place());

    window.show().map_err(|err| err.to_string())?;
    app.tell_storage(&window);
    // Once the window is there: Windows wants to know which one it is.
    let on = app.clone();
    slint::Timer::single_shot(Duration::from_millis(300), move || {
        let Some(window) = on.window.upgrade() else { return };
        match MediaKeys::start(window.window(), send) {
            Ok(keys) => drop(on.media_keys.replace(Some(keys))),
            Err(err) => eprintln!("exomotion: media keys: {err}"),
        }
    });
    // (Not until the last window is closed: the program may only be an icon beside the clock then.)
    let ended = slint::run_event_loop_until_quit();
    app.finish_options();
    app.end_watching();
    app.stop_saving();
    app.end_cutter();
    app.end_cast();
    app.end_remote();
    drop(app.media.take());
    setup::end();
    about::end();
    drop(app.tray.take());
    #[cfg(any(windows, target_os = "linux"))]
    app.end_recorder();
    // First what matters: the rest is only tidying up.
    app.save_settings(&window);
    clockwork.stop();
    picture::detach();
    let hidden = window.hide();
    system::start_again();
    ended.and(hidden).map_err(|err| err.to_string())
}
