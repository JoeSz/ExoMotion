# ExoMotion

[Magyar](README.hu.md)

![The main window, half light and half dark](docs/pictures/main-en.webp)

A video player for Linux and Windows that also records the screen, cuts and converts. It plays nearly everything, because the playing is done by [mpv](https://mpv.io). Nothing has to be
installed: unpack it and start it.

- **Two modes.** With menu and bars, or only the video, where the controls come with the mouse.
- **Your buttons, your keys, your look.** Eight layouts for the controls, 17 skins, a menu bar and an icon bar that can be switched off. You choose the buttons and their order, and every key can be changed.
- **It remembers.** Where you stopped, the sound track, the subtitles, the picture settings and bookmarks of every video, also under another name. Only on your computer.
- **It gets what it needs.** When another program is missing (yt-dlp for video sites, ffmpeg for recording), it asks once and then sets it up by itself.
- **Free and open.** GPL-3.0, no advertisements, no account, nothing is collected. It uses the network only for what you ask it to do.

**Guide:** [English](docs/guide/en.md) · [Magyar](docs/guide/hu.md)

| Your own buttons | Record the screen | Cut without packing again |
|---|---|---|
| ![The buttons in the settings](docs/pictures/buttons-en.webp) | ![The window of the recorder](docs/pictures/recorder-en.webp) | ![Marking parts of a film](docs/pictures/cut-en.webp) |

**It is young.** The player is nearly complete. The recorder on Linux, real HDR and playing on televisions are new and were tried on few computers: please
[tell us](https://github.com/JoeSz/ExoMotion/issues) what does not work.

## What can it do?

**Playing**

- Files, folders, playlists, and addresses: video sites (with yt-dlp), live streams, web radio
- The rest of the folder comes into the list by itself; music shows its cover
- Speed, repeating a part, bookmarks, chapters, one picture forward or back
- Small preview pictures above the slider
- Subtitles from files or from the internet, two at the same time, in time by ear, in the look you like
- Saving a video, or a live stream while it runs

**Picture and sound**

- Brightness, contrast, colours, sharpness, less noise, black bars cut off, zoom, turning, mirroring, 3D films
- HDR films in natural colours on a usual monitor, and as real HDR in full screen on an HDR monitor
- Equalizer, quiet and loud parts nearer together, surround sound for headphones, music equally loud (ReplayGain)
- Dolby Digital and DTS as they are to an amplifier

**Recording the screen**

- A screen, a part of it, or a single window, with everything that is heard and the microphone, each on a track of its own
- The last 1 to 30 minutes, saved afterwards
- The camera in the corner, a ring where the mouse is clicked, pauses, MP4 at the end

**Cutting and converting**

- Cutting without packing again, or exactly to the picture
- Whole folders into MKV, MP4 or WebM with x265, x264, AV1 or the graphics card, or only the sound
- HDR stays HDR, also HDR10+ and Dolby Vision (kinds 8 and 10)

**With other devices**

- On televisions and Chromecast in your network
- Controlled from the phone: with the apps for Kodi, VLC and MPD, with KDE Connect, or on Linux with a page in the browser of the phone

## Getting it

From the [releases](https://github.com/JoeSz/ExoMotion/releases):

| System | File |
|---|---|
| Windows 10 / 11 | `exomotion-…-windows-x86_64.zip`: unpack it, start `exomotion.exe`; it offers to load mpv |
| Linux, everything in one file | `exomotion-…-linux-x86_64.AppImage`: make it executable and start it |
| Linux, small | `exomotion-…-linux-x86_64.tar.gz`: needs Qt 6 and the package `mpv` of your system, and looks like your other Qt programs |

**Settings → System** puts it into the menu of the desktop and into "Open with", and takes it away again. There is no version for macOS.

English, German and Hungarian.

## Building

Rust 1.89 or later: `cargo build --release --workspace`

- Linux: Qt 6 with its headers (qmake6) and a C++ compiler for building, libmpv (package `mpv`) for running.
- Windows: MinGW (windres) for the icons.
- The plugins (`recorder`, `cutter`, `cast`, `remote`, `subtitles`) are programs of their own: each one belongs with its `plugin.toml` into `plugins/NAME` beside ExoMotion.
- `packaging/` makes the archives and the AppImage; `.github/workflows/build.yml` shows all the steps.
- Finding subtitles needs a key of your own for [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) in the file `opensubtitles.key`.

Write your own [plugins](docs/plugins.md) and [skins](docs/skins.md).

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). The coloured icons are from [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) (GPL-3.0) or drawn after them. The skins have licences of their own, each one in its folder.
