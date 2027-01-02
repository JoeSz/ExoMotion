# ExoMotion

English · [Magyar](README.hu.md) · [Deutsch](README.de.md)

![The main window, half light and half dark](docs/pictures/main-en.webp)

A video player for Linux and Windows that also records the screen, cuts and converts. It plays nearly everything, because the playing is done by [mpv](https://mpv.io). Nothing has to be
installed: unpack it and start it.

### [📖 User guide](docs/guide/en.md) · [🛠 For developers](docs/developer/en.md) · [⬇ Download](#download)

- **Your buttons, your keys, your look.** Eight layouts for the controls, 17 skins, a menu bar and an icon bar that can be switched off. You choose the buttons and their order. The keys are those of VLC, and every one can be changed.
- **It remembers.** Where you stopped, the sound track, the subtitles, the picture settings and bookmarks of every video, also under another name. Only on your computer.
- **It gets what it needs.** When another program is missing (yt-dlp for video sites, ffmpeg for recording), it asks once and then sets it up by itself.
- **Free and open.** GPL-3.0, no advertisements, no account, nothing is collected. It uses the network only for what you ask it to do. English, German and Hungarian.

## What it looks like

| Seven more layouts, also without any bars | Skins with colors and icons of their own |
|---|---|
| ![The seven layouts](docs/pictures/layouts.webp) | ![Four of the skins](docs/pictures/skins.webp) |
| **Cut without packing again** | **Convert whole folders** |
| ![Marking parts of a film](docs/pictures/cut-en.webp) | ![The window that converts](docs/pictures/convert-en.webp) |
| **Record the screen** | **Your own buttons** |
| ![The window of the recorder](docs/pictures/recorder-en.webp) | ![The buttons in the settings](docs/pictures/buttons-en.webp) |
| **Colors, sharpness, less noise** | **Subtitles in the look you like** |
| ![The panel for the picture](docs/pictures/picture-en.webp) | ![The panel for the subtitles](docs/pictures/subtitles-en.webp) |

## What it can do

The headings lead to the detailed description in the [user guide](docs/guide/en.md).

| | |
|---|---|
| **[Playing](docs/guide/en.md#first-steps)** | Files, folders, playlists, music with its cover; speed, chapters, one picture forward or back, repeating a part, small preview pictures above the slider |
| **[Going on](docs/guide/en.md#where-was-i)** | Asks whether to go on where you stopped; bookmarks; everything is remembered for each video |
| **[Video sites and live streams](docs/guide/en.md#video-sites-and-live-streams)** | YouTube and many others (with yt-dlp), live streams, web radio; saves a video, or a stream while it runs |
| **[Picture](docs/guide/en.md#picture)** | Brightness, contrast, colors, sharpness, less noise; zoom, turning, black bars cut off, another aspect ratio, combs of old recordings removed, 3D films; HDR |
| **[Sound](docs/guide/en.md#sound)** | Equalizer, quiet and loud parts nearer together, surround sound for headphones, music equally loud, Dolby Digital and DTS as they are to an amplifier |
| **[Subtitles](docs/guide/en.md#subtitles)** | From files, two at the same time, put in time by ear, size, color and font |
| **[Recording](docs/guide/en.md#recording-the-screen)** | A screen, a part of it, a window or the camera, with sound and microphone on tracks of their own; the last 1 to 30 minutes, saved afterwards |
| **[Cutting](docs/guide/en.md#cutting) and [converting](docs/guide/en.md#converting)** | Without packing again, or exactly to the picture; whole folders with x265, x264, AV1 or the graphics card; HDR10+ and Dolby Vision (kinds 8 and 10) stay |
| **[Televisions](docs/guide/en.md#on-a-television) and [phones](docs/guide/en.md#from-the-phone)** | Plays on a Chromecast or a DLNA television; controlled with the apps for Kodi, VLC and MPD, with KDE Connect, or in the browser of the phone |
| **[Settings](docs/guide/en.md#the-settings-page-by-page)** | Layouts, skins, buttons, keys, plugins |

**It is young.** The player is nearly complete. The recorder on Linux, real HDR and playing on televisions are new and were tried on few computers: please
[tell us](https://github.com/JoeSz/ExoMotion/issues) what does not work.

## Download

On the [releases page](https://github.com/JoeSz/ExoMotion/releases/latest):

| System | File |
|---|---|
| Windows 10 / 11 | `exomotion-VERSION-windows-x86_64.zip`: unpack it, start `exomotion.exe`; it offers to load mpv |
| Linux, everything in one file | `exomotion-VERSION-linux-x86_64.AppImage`: make it executable and start it |
| Linux, small | `exomotion-VERSION-linux-x86_64.tar.gz`: needs Qt 6 and the package `mpv` of your system, and looks like your other Qt programs |

- Both files for Linux need glibc 2.39 or newer (Debian 13, Fedora 42, Ubuntu 25.04, Arch …).
- The files are not signed, so Windows may warn at the first start.
- **Settings → System** puts it into the menu of the desktop and into "Open with", and takes it away again. **Help → About ExoMotion** looks for a newer version and puts it in place.
- There is no version for macOS.

### Plugins

Recording, cutting and converting, televisions and the remote control are plugins. They are in every download and can be switched off one by one. More of them belong into the
folder that **Settings → Plugins → Open folder** shows; how to write one: [for developers](docs/developer/en.md#a-first-plugin).

## For developers

**[For developers](docs/developer/en.md)**: [how to build it](docs/developer/building.en.md) on Ubuntu, Fedora, Arch and for Windows, [what the source code looks like](docs/developer/code.en.md), how to test. How to add something to it: [plugins](docs/plugins.md) in any language, [skins](docs/skins.md)
without programming, [translations](docs/developer/en.md#texts-and-languages).

It belongs together with [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) (looking at pictures and changing them) and [ExoImageBrowser](https://github.com/JoeSz/ExoImageBrowser)
(sorting and searching photos). Each of them works alone, too.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). The colored icons are from [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) (GPL-3.0) or drawn after them. The skins have licenses of
their own, each one in its folder.
