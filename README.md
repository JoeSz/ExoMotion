# ExoMotion

A video player with two modes: with menu and bars, or only the video, where the controls come with the mouse. Later it will
record the screen, too. Written in Rust with Slint; the playing is done by [mpv](https://mpv.io) (libmpv).

**It is young: the basic player works, much is still missing** (tracks, subtitles, playlist, settings).

- Linux with a native Qt window, Windows. macOS is meant to work, but nobody has tried it yet.
- English, German and Hungarian.

## Keys

| Key | |
|---|---|
| Space | play, pause |
| ← → | 10 seconds; Shift: 3 seconds, Ctrl: 1 minute, Ctrl+Alt: 5 minutes |
| ↑ ↓, wheel | volume, up to 200 % |
| M, S | mute, stop |
| [ ] = | slower, faster, normal speed |
| F, F11, double click | full screen |
| Ctrl+H | only the video |
| Ctrl+O, Ctrl+Q | open, quit |

## Building

Rust 1.88 or later. `cargo build --release`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: put `libmpv-2.dll` from a [release of mpv](https://github.com/mpv-player/mpv/releases) beside the program.

`EXOMOTION_SETTINGS`, `EXOMOTION_MPV` and `EXOMOTION_MPV_LOG` name other files for settings, library and log.

## License

GPL-3.0-or-later
