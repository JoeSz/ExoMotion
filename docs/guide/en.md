# ExoMotion: guide

Languages: English · [Magyar](hu.md)

![The main window with the list](../pictures/main-en.webp)

## First steps

Open a video or music with a double click in the file manager, drag it into the window, press **Ctrl+O**, or start it like this: `exomotion film.mkv`. The other files of its folder come into the list
by themselves; the menu **File** turns that off. A video stops at its end, music goes on.

There are two modes: with menu and bars, or only the video (**Ctrl+H**). There, and in full screen (**F**, or a double click), the controls come when you move the mouse.

**Settings → System** puts ExoMotion into the menu of the desktop and into "Open with". Nothing is installed, and the same page takes it away again.

## Keys and mouse

All of them can be changed under **Settings → Keys**.

| Key | |
|---|---|
| **Space** | play, pause |
| **← →** | 10 seconds; **Shift**: 3 seconds, **Ctrl**: 1 minute, **Ctrl+Alt**: 5 minutes |
| **↑ ↓**, wheel | volume, up to 200 % |
| **M**, **S** | mute, stop |
| **N**, **P** | next, previous file |
| **R**, **L**, **Ctrl+L** | shuffle, repeat, the list |
| **[ ] =** | slower, faster, normal speed |
| **E**, **Shift+E** | one picture forward, back |
| **A**, **D** | repeat a part (beginning, end, off); bookmark |
| **B**, **J**, **K** | next sound track; sound earlier, later |
| **V**, **Shift+V**, **G**, **H** | next subtitles; hide or show; subtitles earlier, later |
| **Shift+H**, **Shift+J** | subtitles in time by ear |
| **Z**, **C** | size of the picture: the next one; cut off black bars |
| **Ctrl** + wheel | zoom; dragging moves the picture |
| **Ctrl+E**, **Ctrl+Shift+E**, **Ctrl+Alt+E** | picture; sound; look of the subtitles |
| **F**, **F11**, **Ctrl+H** | full screen; only the video |
| **Shift+S** | save this picture |
| **Ctrl+T**, **Ctrl+I** | go to a time, file information |
| **Ctrl+N**, **Ctrl+V** | open an address; the one on the clipboard |
| **Ctrl+X**, **I**, **O** | cut: the bar, a part begins, it ends |
| **Ctrl+K**, **Ctrl+D**, **Ctrl+Alt+R** | convert, play on another device, record the screen |
| **Ctrl+P**, **Ctrl+B**, **Ctrl+Q** | settings; boss key (stops and hides); quit |

## Your own buttons and look

![The page "Buttons" of the settings](../pictures/buttons-en.webp)

- **The bars**: the menu, below it the icon bar, and below the picture the buttons that play. **View → Menu bar** and **Icon bar** hide and show them; **F10**, **Ctrl+M** or the right mouse button on the picture bring the menu back.
- **Settings → Buttons**: switch the buttons of the icon bar and those that play on and off, and drag the rows to put them in order. This counts for every layout and every skin. What does not fit into a narrow window is left out there.
- **Settings → Appearance → Layout**: how the slider and the buttons lie. Besides the usual one there are seven: line, capsules, centre, island, side panel, simple, and floating (as in GNOME Showtime). Every skin goes with every
  layout.
- **Settings → Appearance**: light, dark or as the system; 17 skins with other colours and icons (without one the icons are those of Papirus). More of them can be put into the folder of the skins ([how to make one](../skins.md)).
- **Settings → System**: the icon beside the clock, and a message when a new song begins or something is ready.

## Where was I?

A video that was left in the middle asks whether to go on there (**Settings → Playback**). It is known by its content, so also under another name or in another folder. Its sound track, subtitles, picture
and bookmarks are remembered, too. All of it stays on this computer. **File → Remember nothing for now** and **Forget this video** are there when you do not want that.

## Video sites and live streams

**File → Open an address** (Ctrl+N), **Ctrl+V**, or a link dropped on the window. The pages of video sites need the program yt-dlp, YouTube also Deno. When they are missing, ExoMotion asks once, loads them from
the pages of their projects, checks them, and opens the video. **Settings → Status** shows what is there and brings new versions; sites change often, so old ones stop working.

- Menu **Video**: the quality, and saving the video into the folder "ExoMotion" among your videos.
- **Save this stream from now on**: a live stream is written down as it comes, in its full size, also while you pause.
- Pages with copy protection (Netflix and others) are not supported.

## Picture

**Video → Brightness and colours** (Ctrl+E). It counts for this video only, unless you make it the usual one.

- **Less noise** helps with old or dark recordings.
- **HDR** films get natural colours on a usual monitor by themselves. In full screen on a monitor that has HDR switched on they go out as real HDR (Windows, and Linux with Wayland).
  This is new: **Settings → Video → In usual colours** switches it off.
- If the picture freezes or is broken, choose the processor under **Settings → Video → Who unpacks the video**.

## Sound

- **Audio → Equalizer and channels** (Ctrl+Shift+E): for all videos, or only for this one.
- **Shift+L** brings quiet and loud parts nearer to each other: good at night.
- **Surround sound for headphones**: films with 5.1 or 7.1 sound come from around you.
- **Settings → Playback → Music equally loud** uses what the files say about their loudness (ReplayGain).
- An amplifier on an optical cable or HDMI gets Dolby Digital and DTS as they are, if you switch that on in **Settings → Playback**.

## Subtitles

Those beside the video begin by themselves; others are dropped on the window. A second one can be shown above.

- **Subtitles → Find subtitles on the internet**: first those that were made for exactly this file, else by the name. They come beside the film. (From OpenSubtitles.com, five a day.) A second button opens another
  website in your browser; its address can be changed in the settings.
- Not in time? Press **Shift+H** when you hear a sentence and **Shift+J** when you read it.

## Recording the screen

![The window of the recorder](../pictures/recorder-en.webp)

**File → Record the screen** (Ctrl+Alt+R): a screen, a part of it, a window, or only the camera. **Ctrl+Shift+F9** starts and stops it from everywhere.

- With everything that is heard and the microphone, the first track has both together, and each one follows on a track of its own.
- **Afterwards**: ExoMotion can keep the last 1 to 30 minutes, and a button or **Ctrl+Shift+F10** saves them. It is off until you switch it on; what is not saved is deleted.
- The files are written every second: also after a power cut they can be played.
- **Linux with Wayland**: the desktop asks what may be recorded. A part of the screen, the ring of clicks, the camera in the corner and the keys for everywhere are not offered there.
- The sound of a single program can only be recorded on Windows.

## Cutting

![Marking parts of a film](../pictures/cut-en.webp)

**File → Cut** (Ctrl+X). **I** sets where a part begins, **O** where it ends; as many parts as you like. The old file is never changed.

Usually nothing is packed again: that is quick and loses nothing, but a part begins at the key picture before it. **Exactly to the picture** packs only the pictures around the cut again.

## Converting

![The window for converting](../pictures/convert-en.webp)

**File → Convert videos** (Ctrl+K): files or whole folders into MKV, MP4 or WebM, or only the sound. A smaller CRF is a better picture and a larger file. **Try 10 seconds** shows how it will look and how large it
will be.

- HDR stays HDR if you like. x265 also keeps HDR10+ and Dolby Vision of the kinds 8 and 10, AV1 keeps Dolby Vision. Other kinds of Dolby Vision are left out, and that is told.
- New files are called `NAME_q24.done.mkv`. What is there already is left out, so a folder can be gone on with later.

## Televisions and the phone

- **Playback → Play on another device** (Ctrl+D): Chromecast and televisions with DLNA in your network.
- **Settings → Remote control** is off until you switch it on. Then the apps for other players control ExoMotion: Kore or Yatse for Kodi, VlcFreemote, M.A.L.P. (Android), the official Kodi Remote or MaximumMPD (iPhone).
  Put in the address, the port and the code that you see there. On Linux there is also a page for the browser of the phone.
- **KDE Connect** finds ExoMotion by itself.

## Questions and answers

### How do I get a newer version?

**Help → About ExoMotion → Look for a newer version.** Only this button asks GitHub. The new version is loaded, checked and tried before it takes the place of the old one; if anything goes wrong, the old one stays.

### Does it send anything to the internet?

Only for what you ask it to do: opening an address, finding subtitles (the fingerprint and the name of the film), loading a missing program. There is no account, and nothing is collected.

### Where is everything kept?

In the folder of the settings: Windows `%APPDATA%\exomotion`, Linux `~/.config/exomotion` and `~/.local/share/exomotion`. Recordings and saved videos lie in the folder "ExoMotion" among your videos.

### The small package or the AppImage?

The AppImage has everything in it and runs without installing. The small one uses Qt and mpv of your system: it looks like your other programs and gets new versions of mpv with the system.

### Windows warns when it is started for the first time

The program is not signed: that costs money every year. The checksums on the page of the release tell whether your file is the right one.

### Can it play protected DVDs or Blu-rays?

No. Discs are not supported.
