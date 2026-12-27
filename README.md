# ExoMotion

A video player with two modes: with menu and bars, or only the video, where the controls come with the mouse. On Windows it also
records the screen. Written in Rust with Slint; the playing is done by [mpv](https://mpv.io) (libmpv).

**It is young: the player is nearly complete**, the recorder has just begun (Windows first, Linux follows).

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
| A, D | repeat a part (beginning, end, off); bookmark |
| Z, C | size of the picture: the next one; cut off black bars |
| Ctrl + wheel, Ctrl++, Ctrl+-, Ctrl+0 | zoom; dragging moves the picture |
| Ctrl+R, Ctrl+Shift+R, Ctrl+E | turn; brightness and colours |
| Ctrl+Shift+E, Shift+L | equalizer and channels; bring quiet and loud parts nearer to each other |
| Ctrl+Alt+E | look of the subtitles |
| Shift+H, Shift+J | subtitles in time by ear: "I hear the sentence now", "I read it now" |
| Shift+S, Shift+O | save this picture; and open it in ExoImageViewer |
| F, F11, double click | full screen |
| Ctrl+H | only the video |
| Ctrl+N, Ctrl+V | open an address; the one on the clipboard |
| Ctrl+Alt+R | record the screen (Windows); Ctrl+Shift+F9 starts and stops it from everywhere |
| Ctrl+O, Ctrl+F, Ctrl+Q | open files, open a folder, quit |
| Ctrl+P, Ctrl+B | settings, boss key (stops and hides) |

## Installing

Nothing has to be installed: unpack it anywhere and start it. **Settings → System** puts it into the menu of the desktop and into "Open with", and
takes it away again.

- Linux: needs Qt 6 and the package `mpv` of the system.
- Windows: ExoMotion offers to load mpv when it is missing, or put `libmpv-2.dll` beside it.

The media keys of keyboards and headphones work, also when another window is in front.

## Building

Rust 1.88 or later. `cargo build --release --workspace`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: MinGW (windres) for the icons. The recorder is a program of its own: `recorder.exe` and its `plugin.toml` belong into `plugins/recorder` beside
  `exomotion.exe`.

## Playlist and music

- The other videos of the folder come into the list by themselves (menu **File** turns that off). A video stops at its end, music goes on.
- The list at the right side: double click plays, dragging moves, the search field finds. Lists are opened and saved as m3u.
- Music shows its cover, title and artist.

## Where was I

- A video that was left in the middle asks whether to go on there (**Settings → Playback**: ask, go on, or begin at the beginning).
- It is known by its content, so also under another name or in another folder. Its sound track, subtitles, picture settings and bookmarks are
  remembered, too, for every video and without a limit. Everything stays on this computer (`memory.db` beside the settings).
- **File → Remember nothing for now**, **Forget this video**, and "Forget all videos" in the settings.

## Streams and web pages

- **File → Open an address**, Ctrl+V, or a link dropped on the window: videos and music on the web, live streams (HLS, DASH, RTSP, RTMP, SRT), web radio.
- The pages of video sites need [yt-dlp](https://github.com/yt-dlp/yt-dlp) on your system, YouTube also Deno (or Node 22). They have to be new, so they do
  not come with ExoMotion: **Settings → Status** shows what is there, what is old, and how to get or update it.
- Menu **Video**: the quality, and saving a video (into the folder "ExoMotion" among your videos). Pages with copy protection (DRM) are not supported.

## Recording (Windows)

- **File → Record the screen**: a screen, a part of it or one window, with everything that is heard and the microphone. With both, the first sound track
  has them together, and each one follows on a track of its own. Of a window it can also be only the sound of its program (Windows 11, or a late Windows 10).
- A pause in between, a countdown before it, a yellow ring where the mouse is clicked, and an MP4 at the end (packed anew, not compressed again), if you like.
- It needs ffmpeg and offers to load it. It finds out by itself what works best on this computer: Windows.Graphics.Capture and the graphics card, or the old
  way and the processor.
- A red point and the time are always seen while it records; the window of the recorder is not in the recording. The files are Matroska (.mkv) in the
  folder "ExoMotion" among your videos, written every second: also after a power cut they can be played.

## Plugins

**Settings → Plugins** shows what is there; the recorder is one of them and can be switched off. Others are folders that are put beside the settings
(**Open folder**), and they stay off until you switch them on. Their actions are in **File → Plugins**. How to write one: [docs/plugins.md](docs/plugins.md).

## Picture

- Menu **Video**: size (whole picture, fill, width, height, 1:1), zoom, turning and mirroring, brightness and colours, sharpness, red-cyan 3D.
- Nothing is ever cut off by itself: filling the window and cutting off black bars only happen when you ask for it.
- The mouse over the slider shows a small picture of that place.
- All of it counts for this video only; "Usual for all videos" makes it the beginning for the others.

## Subtitles and sound

- A subtitle file beside the video (also in a folder `subs` or `subtitles`) is shown by itself, first the one in the language of the
  window. Subtitles inside the video are off until you choose them. Files can also be dropped on the video.
- **Subtitles → Look of the subtitles**: size, place, font, colour, a dark box. A second language can be shown at the upper edge.
- **Audio → Equalizer and channels**: the equalizer counts for all videos, or only for this one; quiet and loud parts can be brought nearer to
  each other, for this video or for all.
- With an amplifier on an optical cable or HDMI: menu **Audio → Amplifier**. Dolby Digital and DTS are handed over as they are; volume and
  speed are then set at the amplifier.

If ExoMotion ever ends by itself, `crash.txt` beside the settings says why. It is sent nowhere.

`EXOMOTION_SETTINGS`, `EXOMOTION_MPV` and `EXOMOTION_MPV_LOG` name other files for settings, library and log.

## License

GPL-3.0-or-later
