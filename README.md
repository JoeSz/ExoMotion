# ExoMotion

A video player with two modes: with menu and bars, or only the video, where the controls come with the mouse. Later it will
record the screen, too. Written in Rust with Slint; the playing is done by [mpv](https://mpv.io) (libmpv).

**It is young: it plays, with sound and subtitle tracks, but much is still missing** (playlist, settings, packages).

- Linux with a native Qt window, Windows. macOS is meant to work, but nobody has tried it yet.
- English, German and Hungarian.

## Keys

| Key | |
|---|---|
| Space | play, pause |
| ← → | 10 seconds; Shift: 3 seconds, Ctrl: 1 minute, Ctrl+Alt: 5 minutes |
| ↑ ↓, wheel | volume, up to 200 % |
| M, S | mute, stop |
| B, J, K | next sound track; sound earlier, later |
| V, Shift+V, G, H | next subtitles; hide or show; subtitles earlier, later |
| E, Shift+E | one picture forward, back |
| Shift+N, Shift+P | next, previous chapter |
| Ctrl+T, Ctrl+I | go to a time, file information |
| [ ] = | slower, faster, normal speed |
| F, F11, double click | full screen |
| Ctrl+H | only the video |
| Ctrl+O, Ctrl+Q | open, quit |

## Building

Rust 1.88 or later. `cargo build --release`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: put `libmpv-2.dll` from a [release of mpv](https://github.com/mpv-player/mpv/releases) beside the program.

## Subtitles and sound

- A subtitle file beside the video (also in a folder `subs` or `subtitles`) is shown by itself, first the one in the language of the
  window. Subtitles inside the video are off until you choose them. Files can also be dropped on the video.
- With an amplifier on an optical cable or HDMI: menu **Audio → Amplifier**. Dolby Digital and DTS are handed over as they are; volume and
  speed are then set at the amplifier.

`EXOMOTION_SETTINGS`, `EXOMOTION_MPV` and `EXOMOTION_MPV_LOG` name other files for settings, library and log.

## License

GPL-3.0-or-later
