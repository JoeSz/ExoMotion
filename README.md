# ExoMotion

A video player with two modes: with menu and bars, or only the video, where the controls come with the mouse. On Windows and Linux it
also records the screen. Written in Rust with Slint; the playing is done by [mpv](https://mpv.io) (libmpv).

**It is young: the player is nearly complete**; the recorder on Linux, real HDR, cutting, converting, playing on televisions and the remote control are new.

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
| Ctrl+X, I, O | cut: open the bar, a part begins, it ends |
| Ctrl+K | convert videos |
| Ctrl+D | play on another device |
| Ctrl+Alt+R | record the screen; Ctrl+Shift+F9 starts and stops it from everywhere (not on Wayland) |
| Ctrl+O, Ctrl+F, Ctrl+Q | open files, open a folder, quit |
| Ctrl+P, Ctrl+B | settings, boss key (stops and hides) |

## Installing

Nothing has to be installed: unpack it anywhere and start it. **Settings → System** puts it into the menu of the desktop and into "Open with", and
takes it away again.

- Linux, everything in one file: the **AppImage** has Qt, mpv and ffmpeg in it. Make it executable and start it.
- Linux, small (`.tar.gz`): needs Qt 6 and the package `mpv` of the system, and looks like your other Qt programs. `ffmpeg` for recording, cutting and converting.
- Windows: ExoMotion offers to load mpv when it is missing, or put `libmpv-2.dll` beside it.

The media keys of keyboards and headphones work, also when another window is in front.

## Building

Rust 1.89 or later. `cargo build --release --workspace`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: MinGW (windres) for the icons. The recorder is a program of its own: `recorder.exe` and its `plugin.toml` belong into `plugins/recorder` beside
  `exomotion.exe`; the same with `cutter`, on Linux too.

## Playlist and music

- The other videos of the folder come into the list by themselves (menu **File** turns that off). A video stops at its end, music goes on.
- The list at the right side: double click plays, dragging moves, the search field finds. Lists are opened and saved as m3u.
- Music shows its cover, title and artist. **Settings → Playback → Music equally loud**: uses what the files say about their loudness (ReplayGain).
- **Audio → Surround sound for headphones**: films with 5.1 or 7.1 sound come from around you.

## Picture

**Video → Brightness and colours** (Ctrl+E) also has "Less noise" for old or dark recordings; the graphics card does the work.

**HDR films** are fitted to a usual monitor by themselves. In full screen on a monitor that has HDR switched on they go out as real HDR (Windows, and Linux
with Wayland; KDE tells by itself whether HDR is on, elsewhere choose "Always"). Your buttons and keys work there, too. **This is new and was not tried on a real HDR
monitor yet**: **Settings → Video → In usual colours** switches it off.

**Settings → Video** also says who unpacks the video: the graphics card in one of the ways that this computer has, or the processor. Take the processor when the
picture freezes or is broken. Under Linux the window can be drawn without the graphics card, too.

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
- **Save this stream from now on** (menu Video, on live streams): ffmpeg writes down what comes, as it is, until you stop it. The file has the full size and quality of the
  stream, whatever the window does, and it goes on while you pause. The stream is loaded a second time for that.

## Recording

- **File → Record the screen**: a screen, a part of it or one window, with everything that is heard and the microphone. With both, the first sound track
  has them together, and each one follows on a track of its own. Of a window it can also be only the sound of its program (Windows 11, or a late Windows 10).
- A pause in between, a countdown before it, a yellow ring where the mouse is clicked, and an MP4 at the end (packed anew, not compressed again), if you like.
- **Camera**: in the corner, as a small window that is dragged with the mouse and made larger with the wheel, also while it records; or only the camera.
  It never goes on by itself.
- **Afterwards**: ExoMotion can keep the last 1 to 30 minutes, and a button or Ctrl+Shift+F10 saves them. It is off until you switch it on, it is
  seen while it runs, and what is not saved is deleted.
- It needs ffmpeg (Windows: a button loads it). It finds out by itself what works best on this computer: Windows.Graphics.Capture and the graphics card, or the old
  way and the processor.
- **Linux**: with X11 screens, parts and windows are recorded by ffmpeg itself; the window of the recorder is minimized meanwhile, and its title tells the time. With Wayland the
  desktop asks what may be recorded; that needs GStreamer with its plugin for PipeWire (Arch: `gst-plugin-pipewire`, Debian: `gstreamer1.0-pipewire`). There a part of the
  screen, the ring of clicks and the small window of the camera are not offered. The sound of a single program is only for Windows until now.
- A red point and the time are always seen while it records; on Windows the window of the recorder is not in the recording. The files are Matroska (.mkv) in the
  folder "ExoMotion" among your videos, written every second: also after a power cut they can be played.

## Cutting and converting

Needs ffmpeg (Linux: the package of the system; Windows: a button loads it). The old file is never changed.

- **File → Cut** (Ctrl+X): I sets where a part begins, O where it ends; as many parts as you like, into one file or each into its own.
- Usually nothing is packed again: that is quick and loses nothing, but a part begins at the key picture before it, and ExoMotion says where that is.
  **Exactly to the picture** packs only the pictures around the cut again (H.264 and HEVC; others are packed again as a whole).
- **File → Convert videos** (Ctrl+K): files or whole folders into MKV, MP4 or WebM with x265, x264, AV1 or the graphics card, or only the sound (MP3, M4A, FLAC).
  CRF, speed, 10 bits, size, black bars; HDR stays HDR or becomes usual colours; a trial of 10 seconds shows how it will look and how large it will be.
- **HDR10+ and Dolby Vision**: x265 keeps both (Dolby Vision of the kinds 8 and 10, as from phones and many files from the web), AV1 keeps Dolby Vision. After packing, HDR10+ is
  compared with the old film, picture by picture. What cannot be kept is told: other kinds of Dolby Vision are left out, HDR10+ becomes HDR10 with AV1 and the graphics card.
  With Dolby Vision the black bars stay.
- New files are called `NAME_q24.done.mkv`. What is there already is left out, so a folder can be gone on with later.

## On the television, and from the phone

- **Playback → Play on another device** (Ctrl+D): Chromecast and televisions with DLNA in your network. The usual buttons and keys then work there.
- **Settings → Remote control**: off until you switch it on. Then the free apps for other players control ExoMotion, too: playing, position, volume, tracks, the list.
  Put the address, the port and the code (as the password) that you see there into the app:

  | | Android | iPhone |
  |---|---|---|
  | Kodi | [Kore](https://github.com/xbmc/Kore), Yatse | [Official Kodi Remote](https://github.com/xbmc/Official-Kodi-Remote-iOS), SYBU for Kodi |
  | VLC | [VlcFreemote](https://github.com/nicolasbrailo/VlcFreemote), Wifi Remote Play | only with advertisements |
  | MPD | [M.A.L.P.](https://gitlab.com/gateship-one/malp) | [MaximumMPD](https://github.com/rbackhouse/MaximumMPD) |
  | MPC-HC (without a password) | Wifi Remote Play | |

  On Linux there is also a page for the browser of the phone, without an app: read the QR code with its camera. Only devices of your own network can reach any of this.
- **KDE Connect** needs no setting: its media control finds ExoMotion by itself, on Linux and on Windows.

## Plugins

**Settings → Plugins** shows what is there; the recorder is one of them and can be switched off. Others are folders that are put beside the settings
(**Open folder**), and they stay off until you switch them on. Their actions are in **File → Plugins**. How to write one: [docs/plugins.md](docs/plugins.md).

## Subtitles from the internet

**Subtitles → Find subtitles on the internet**: first those that were made for exactly this file, else by the name of the film. They come beside the film and are shown at once.
From [OpenSubtitles.com](https://www.opensubtitles.com), five a day without an account. Nothing is asked before you open this window.
A second button opens another website in the browser with the name of the film; its address can be changed in **Settings → Subtitles from the internet**.

## Buttons, tray, messages

- **Settings → Buttons**: which buttons are below the picture, and in what order.
- **Settings → System**: the icon beside the clock (play, next, previous, show, quit), and a message when a new song begins, or something is saved or
  converted while another window is in front. Both can be switched off. GNOME needs an extension for the icon.

## Appearance

**Settings → Appearance**: light, dark or as the system, and **skins**, which bring other colours and, if they have any, other icons. Sixteen come with the program,
thirteen of them with icons (their licences are inside). A skin is a folder or one zip file and works in ExoImageViewer, ExoImageBrowser and ExoMotion alike. How to make one: [docs/skins.md](docs/skins.md).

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
