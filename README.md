# ExoMotion

A video player with two modes: with menu and bars, or only the video, where the controls come with the mouse. Later it will
record the screen, too. Written in Rust with Slint; the playing is done by [mpv](https://mpv.io) (libmpv).

**It is young: the player is nearly complete**, the recorder is to come.

- Linux with a native Qt window, Windows. macOS is meant to work, but nobody has tried it yet.
- English, German and Hungarian.

## Keys

All of them can be changed in the settings (Ctrl+P); language, colours, the icon and the subtitles are there, too.

| Key | |
|---|---|
| Space | play, pause |
| ← → | 10 seconds; Shift: 3 seconds, Ctrl: 1 minute, Ctrl+Alt: 5 minutes |
| ↑ ↓, wheel | volume, up to 200 % |
| M, S | mute, stop |
| B, J, K | next sound track; sound earlier, later |
| V, Shift+V, G, H | next subtitles; hide or show; subtitles earlier, later |
| E, Shift+E | one picture forward, back |
| N, P | next, previous file |
| R, L, Ctrl+L | shuffle, repeat, the list |
| Shift+N, Shift+P | next, previous chapter |
| Ctrl+T, Ctrl+I | go to a time, file information |
| [ ] = | slower, faster, normal speed |
| F, F11, double click | full screen |
| Ctrl+H | only the video |
| Ctrl+O, Ctrl+F, Ctrl+Q | open files, open a folder, quit |
| Ctrl+P, Ctrl+B | settings, boss key (stops and hides) |

## Installing

Nothing has to be installed: unpack it anywhere and start it. **Settings → System** puts it into the menu of the desktop and into "Open with", and
takes it away again.

- Linux: needs Qt 6 and the package `mpv` of the system.
- Windows: ExoMotion offers to load mpv when it is missing, or put `libmpv-2.dll` beside it.

The media keys of keyboards and headphones work, also when another window is in front.

## Building

Rust 1.88 or later. `cargo build --release`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: MinGW (windres) for the icons.

## Playlist and music

- The other videos of the folder come into the list by themselves (menu **File** turns that off). A video stops at its end, music goes on.
- The list at the right side: double click plays, dragging moves, the search field finds. Lists are opened and saved as m3u.
- Music shows its cover, title and artist.

## Subtitles and sound

- A subtitle file beside the video (also in a folder `subs` or `subtitles`) is shown by itself, first the one in the language of the
  window. Subtitles inside the video are off until you choose them. Files can also be dropped on the video.
- With an amplifier on an optical cable or HDMI: menu **Audio → Amplifier**. Dolby Digital and DTS are handed over as they are; volume and
  speed are then set at the amplifier.

`EXOMOTION_SETTINGS`, `EXOMOTION_MPV` and `EXOMOTION_MPV_LOG` name other files for settings, library and log.

## License

GPL-3.0-or-later
