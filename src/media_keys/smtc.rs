//! SystemMediaTransportControls of Windows 10 and 11, for a program that is no "app" (through its window).
use super::{Order, Playing};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::core::{factory, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    SystemMediaTransportControls, SystemMediaTransportControlsButton,
    SystemMediaTransportControlsButtonPressedEventArgs, SystemMediaTransportControlsTimelineProperties,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

pub struct MediaKeys {
    controls: SystemMediaTransportControls,
    shown: Playing,
    /// When Windows was told last how far the film is.
    told: Option<Instant>,
}

/// Windows counts in 100 nanoseconds.
fn span(seconds: f64) -> TimeSpan {
    TimeSpan { Duration: (seconds.max(0.0) * 10_000_000.0) as i64 }
}

impl MediaKeys {
    pub fn start(window: &slint::Window, orders: Sender<Order>) -> Result<MediaKeys, String> {
        let handle = window.window_handle();
        let handle = handle.window_handle().map_err(|err| err.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else { return Err("no window".into()) };
        let window = HWND(handle.hwnd.get() as *mut _);
        let make = || -> windows::core::Result<SystemMediaTransportControls> {
            let interop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
            // SAFETY: the window of this program, which lives until the end.
            let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(window)? };
            controls.SetIsPlayEnabled(true)?;
            controls.SetIsPauseEnabled(true)?;
            controls.SetIsStopEnabled(true)?;
            let jumps = orders.clone();
            let pressed = move |_: windows::core::Ref<'_, SystemMediaTransportControls>,
                                args: windows::core::Ref<
                '_,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                let order = match args.ok()?.Button()? {
                    SystemMediaTransportControlsButton::Play => Order::Play,
                    SystemMediaTransportControlsButton::Pause => Order::Pause,
                    SystemMediaTransportControlsButton::Stop => Order::Stop,
                    SystemMediaTransportControlsButton::Next => Order::Next,
                    SystemMediaTransportControlsButton::Previous => Order::Previous,
                    _ => return Ok(()),
                };
                let _ = orders.send(order);
                Ok(())
            };
            controls.ButtonPressed(&TypedEventHandler::new(pressed))?;
            // (Only with this the panel of Windows and KDE Connect offer to go to another place.)
            let moved = move |_: windows::core::Ref<'_, SystemMediaTransportControls>,
                              args: windows::core::Ref<'_, PlaybackPositionChangeRequestedEventArgs>| {
                let to = args.ok()?.RequestedPlaybackPosition()?.Duration as f64 / 10_000_000.0;
                let _ = jumps.send(Order::GoTo(to));
                Ok(())
            };
            controls.PlaybackPositionChangeRequested(&TypedEventHandler::new(moved))?;
            Ok(controls)
        };
        let controls = make().map_err(|err| err.to_string())?;
        Ok(MediaKeys { controls, shown: Playing::default(), told: None })
    }

    /// Tells Windows what is different from the last time.
    pub fn show(&mut self, now: &Playing) {
        let old = std::mem::replace(&mut self.shown, now.clone());
        // Windows goes on counting by itself: it is told every few seconds, and at once when something is different.
        let gone = self.told.map(|told| told.elapsed());
        let changed = (old.loaded, old.paused, old.duration) != (now.loaded, now.paused, now.duration)
            || (now.position - old.position).abs() > 1.5;
        let timeline = changed || (now.loaded && gone.is_none_or(|gone| gone > Duration::from_secs(4)));
        if timeline {
            self.told = Some(Instant::now());
        }
        let tell = || -> windows::core::Result<()> {
            if (old.loaded, old.paused) != (now.loaded, now.paused) {
                self.controls.SetIsEnabled(now.loaded)?;
                self.controls.SetPlaybackStatus(match (now.loaded, now.paused) {
                    (false, _) => MediaPlaybackStatus::Stopped,
                    (true, true) => MediaPlaybackStatus::Paused,
                    (true, false) => MediaPlaybackStatus::Playing,
                })?;
            }
            if (old.can_next, old.can_previous) != (now.can_next, now.can_previous) {
                self.controls.SetIsNextEnabled(now.can_next)?;
                self.controls.SetIsPreviousEnabled(now.can_previous)?;
            }
            if (&old.title, &old.artist) != (&now.title, &now.artist) {
                let display = self.controls.DisplayUpdater()?;
                display.SetType(MediaPlaybackType::Music)?;
                let texts = display.MusicProperties()?;
                texts.SetTitle(&HSTRING::from(&now.title))?;
                texts.SetArtist(&HSTRING::from(&now.artist))?;
                display.Update()?;
            }
            if timeline {
                let line = SystemMediaTransportControlsTimelineProperties::new()?;
                let end = if now.loaded { span(now.duration) } else { span(0.0) };
                line.SetStartTime(span(0.0))?;
                line.SetMinSeekTime(span(0.0))?;
                line.SetEndTime(end)?;
                line.SetMaxSeekTime(end)?;
                line.SetPosition(if now.loaded { span(now.position) } else { span(0.0) })?;
                self.controls.UpdateTimelineProperties(&line)?;
            }
            Ok(())
        };
        // (Whatever goes wrong here is no reason to disturb the film.)
        let _ = tell();
    }
}
