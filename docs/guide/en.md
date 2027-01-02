# ExoMotion: user guide

Languages: English · [Magyar](hu.md) · [Deutsch](de.md)

![The main window with the list](../pictures/main-en.webp)

What do you want to do?

| | |
|---|---|
| Begin | [First steps](#first-steps) · [The window](#the-window) · [Keys and mouse](#keys-and-mouse) · [The list](#the-list) · [Where was I?](#where-was-i) |
| Watch and listen | [Video sites and live streams](#video-sites-and-live-streams) · [Picture](#picture) · [Sound](#sound) · [Subtitles](#subtitles) |
| Make something | [Recording the screen](#recording-the-screen) · [Cutting](#cutting) · [Converting](#converting) |
| Other devices | [On a television](#on-a-television) · [From the phone](#from-the-phone) |
| Make it yours | [Your own buttons and look](#your-own-buttons-and-look) · [The settings, page by page](#the-settings-page-by-page) · [Command line](#command-line) |
| Help | [Questions and answers](#questions-and-answers) |

## First steps

Open a video or music with a double click in the file manager, by dropping it on the window, with **Ctrl+O**, or with `exomotion film.mkv`. **File → Open a folder** (Ctrl+F) takes everything in it,
**File → Opened last** has what you opened before.

As long as nothing is open, the window has a field for that: drop a video on it, or click it.

The rest of the folder comes into the list by itself; **Settings → Playback** switches that off. A video stops at its last picture, music goes on with the next song.

There are two modes: with menu and bars, or only the video (**Ctrl+H**). There, and in full screen (**F** or a double click), the controls come when you move the mouse.

**Settings → System** puts ExoMotion into the menu of your desktop and into "Open with". Nothing is installed, and the same page takes it away again.

It plays what [mpv](https://mpv.io) can play: MKV, MP4, WebM, AVI, MOV, TS, WMV and many more, and for music MP3, FLAC, Ogg, Opus, M4A, WAV and others.

## The window

From top to bottom: the menu, the icon bar, the picture, and the slider with the buttons that play.

- **The slider**: click or drag. With the mouse above it, a small picture shows which scene is there.
- **The list** (Ctrl+L) opens at the right.
- **The right mouse button** on the picture opens a menu with the whole of **Video** (size, aspect ratio, cutting to a ratio, zoom …), **Audio** (track, output …) and **Subtitles**; it also brings the menu bar back. What you set there counts for the playing only, the file stays as it is.
- **View → File information** (Ctrl+I) shows size, codecs, bit rate and how many pictures were lost.
- **View → Media information** (Ctrl+Shift+I) opens a window with what is written in the file (title, artist, year …), **Codec information** (Ctrl+J) the same window with every stream: codec, size, bit rate, language. The values can be marked and copied.
- When you jump in a film, its picture tells at the upper right where you are, and when you change the volume, how loud it is, in the font, size and color of the subtitles.
- **T** shows the time for a moment, and how much is left.
- **In full screen** (and with only the video) the controls lie over the picture and go away after two seconds. Two buttons are only there: one puts them across the whole width at the lower edge, or lets them float again; the other opens a small
  panel for their look: color, opacity and round corners.

![The panel with the file information](../pictures/information-en.webp)

The menu bar (**F10**) and the icon bar are switched on and off in the menu **View**. How to choose the buttons: [Your own buttons and look](#your-own-buttons-and-look).

## Keys and mouse

They are those of VLC wherever both programs can do the same. All of them can be changed under **Settings → Keys**.

| Key | |
|---|---|
| **Space** | play, pause |
| **← →** | 10 seconds; **Shift**: 3 seconds, **Ctrl**: 1 minute, **Ctrl+Alt**: 5 minutes |
| **↑ ↓**, wheel | volume, up to 200 %; a double click on its slider gives 100 % |
| **M**, **S** | mute, stop |
| **N**, **P** | next, previous file |
| **R**, **L**, **Ctrl+L** | shuffle, repeat, the list |
| **[ ] =** | slower, faster, normal speed |
| **E**, **Shift+E** | one picture forward, back |
| **Shift+N**, **Shift+P** | next, previous chapter |
| **X**, **Ctrl+B** | repeat a part (beginning, end, off); bookmark |
| **B**, **J**, **K** | next sound track; sound earlier, later |
| **V**, **Shift+V**, **G**, **H** | next subtitles; hide or show; subtitles earlier, later |
| **Shift+H**, **Shift+J** | subtitles in time by ear |
| **W** | improve the picture: natural, wow, dark film, off |
| **A**, **C**, **D** | size of the picture: the next one; cut off black bars; remove combs: automatic, always, off |
| **Shift+A**, **Shift+C** | aspect ratio: the next one; cut to a ratio: the next one |
| **Ctrl** + wheel | zoom; dragging moves the picture; **Ctrl+0**: without zoom |
| **Alt+R**, **Ctrl+Shift+R** | turn to the right, to the left |
| **Ctrl+E**, **Ctrl+Shift+E**, **Ctrl+Alt+E** | picture; sound; look of the subtitles |
| **Shift+L** | quiet and loud parts nearer to each other |
| **F**, **F11**, **Ctrl+H**, **Esc** | full screen; only the video; back |
| **Shift+S**, **Shift+O** | save this picture; save it and open it in ExoImageViewer |
| **T**, **Ctrl+T**, **Ctrl+I** | show the time, go to a time, file information |
| **Ctrl+Shift+I**, **Ctrl+J** | media information, codec information |
| **Ctrl+O**, **Ctrl+F** | open files, a folder |
| **Ctrl+N**, **Ctrl+V**, **Shift+R** | open an address; the one on the clipboard; save the video or the stream from the web |
| **Ctrl+Y** | save the list |
| **Ctrl+X**, **I**, **O** | cut: the bar, a part begins, it ends |
| **Ctrl+R**, **Ctrl+D**, **Ctrl+Alt+R** | convert, play on another device, record the screen |
| **Ctrl+P**, **Ctrl+Shift+B**, **Ctrl+Q** | settings; boss key (stops and hides); quit |
| **F1**, **Shift+F1**, **F10** | this guide, about, the menu bar |

The media keys of keyboards and headphones work, too, also when another program is in front.

## The list

**Ctrl+L** opens it. A double click plays a file, dragging puts it in another place, the field above it searches. Files that you drop on the list are added; files that you drop on the picture replace it.

- **Shuffle** (R) and **Repeat** (L: the whole list, this file, off) are in the menu **Playback** and below the list.
- **File → Save the list** (Ctrl+Y) writes an `.m3u8` file, which other players also read. Such lists are opened like any other file.
- What was taken out of the list comes back with **Undo** in the message that appears.
- For music the window shows the cover, if there is one, with the title and the artist.

## Where was I?

![The question whether to go on](../pictures/question-en.webp)

A video that was left in the middle asks whether to go on there. It is known by its content, so also under another name or in another folder. Its sound track, subtitles, picture and bookmarks are
remembered, too. All of it stays on this computer.

- Only **Enter**, **Esc** and the two buttons answer the question; the space bar does not.
- If it began from the beginning, a button on the picture and **Playback → Go on at …** lead back to the old place. That is not forgotten until you have got past it.
- **Settings → Playback** can also go on without asking, or always begin at the beginning.
- It does not ask when the video is shorter than three minutes, was left in the first minute, or was nearly over.
- **Bookmarks** (Ctrl+B) are set at a place and listed in **Playback → Bookmarks**.
- **File → Remember nothing for now** and **Forget this video** are there when you do not want that; **Settings → Playback → Forget all videos** forgets everything.

## Video sites and live streams

![The field for an address](../pictures/address-en.webp)

**File → Open an address** (Ctrl+N), **Ctrl+V**, or a link dropped on the window. An address can be a video, a live stream, web radio, or the page of a video site.

The pages of video sites need the program yt-dlp, YouTube also Deno. When they are missing, ExoMotion asks once, loads them from the pages of their projects, checks them, and opens the video.
**Settings → Status** shows what is there and brings new versions; sites change often, so old ones stop working.

- **Video → Quality on web pages**: how large the picture may be, or only the sound.
- **Video → Save this video from the web** puts it into the folder "ExoMotion" among your videos.
- **Save this stream from now on** writes a live stream down as it comes, in its full size, also while you pause. The same entry ends it.
- Pages with copy protection (Netflix and others) are not supported.

## Picture

![The panel for the picture](../pictures/picture-en.webp)

**Video → Brightness and colors** (Ctrl+E) opens the panel. It counts for this video only, unless you press **Usual for all videos**; **As usual** takes everything back.

- **Improve the picture** (W) measures each picture and sets light, haze, contrast and color by itself: **Natural**, **Wow** (deep and colorful) or **Dark film**. **Strength** says how much. Off at first; the graphics card does it, and the file stays as it is. Not for HDR films.
- **Brightness**, **Contrast**, **Saturation**, **Gamma**, **Hue** and **Sharpness**.
- **Less noise** helps with old or dark recordings. The graphics card does it.
- **Smooth bands in even colors** helps when a sky has steps in it.
- **Video → Video track** chooses the picture when a file has several, such as another angle. It is remembered for this video.
- **Video → Size** (A): the whole picture, fill the window, as wide or as high as the window, or its original size. **Video → Zoom** and **Ctrl** with the wheel enlarge it, dragging moves it.
- **Video → Aspect ratio** (Shift+A) stretches the picture when the video says something wrong; **Video → Cut to a ratio** (Shift+C) cuts off what is beyond it, for bars that C does not find. Only while watching, and remembered for this video; the file stays as it is.
- **Video → Cut off black bars** (C) looks for them and cuts them off. It never happens by itself.
- **Video → Turn** turns and mirrors films from a phone that lie on their side.
- **Combs** in moving things (old television, camcorders, DVDs) go away by themselves where the video says that it has them. If you still see some, press **D**: then they are always removed.
- **Video → 3D for red and cyan glasses** is for films that have both pictures in them, side by side or one above the other.
- **Shift+S** saves this picture into the folder "ExoMotion" among your pictures.

### HDR

HDR films get natural colors on a usual monitor by themselves. In full screen on a monitor that has HDR switched on they go out as real HDR (Windows, and Linux with Wayland). This is new:
**Settings → Video → In usual colors** switches it off.

Dolby Vision films play as usual HDR. The kind 5, which some streaming services use, has nothing but Dolby Vision in it: its colors are wrong at the moment.

### If the picture freezes or is broken

Choose the processor under **Settings → Video → Who unpacks the video**. It is slower, but does not depend on the graphics card.

## Sound

![The panel for the sound](../pictures/sound-en.webp)

- **Audio → Track** (B) and **Output** choose the language and the loudspeakers. **Output** has every device once; the same ones by way of another sound system are under **All other outputs**. **Add a sound file** plays another file with the video.
- **Audio → Equalizer and channels** (Ctrl+Shift+E): ten bands and ready-made settings. They count for all videos, or, with **This equalizer only for this video**, only for this one. **Channels** makes it mono, plays only one side, or exchanges
  left and right.
- **Bring quiet and loud parts nearer to each other** (Shift+L): speech can be understood and explosions do not wake anybody.
- **Surround sound for headphones**: films with 5.1 or 7.1 sound come from around you.
- **Sound later** and **Sound earlier** (K, J) when lips and voices do not fit together.
- **Settings → Playback → Music equally loud** uses what the files say about their loudness (ReplayGain).

### An amplifier on an optical cable or HDMI

**Settings → Playback → Hand over Dolby Digital and DTS as they are** gives the sound to the amplifier without changing it. **Turn other 5.1 sound into Dolby Digital** does that with everything else, because an optical
cable has only room for two channels otherwise. Volume and speed are then set at the amplifier. Choose its output in the menu **Audio**.

## Subtitles

![The panel for the look of the subtitles](../pictures/subtitles-en.webp)

Those beside the video (`film.srt`, `film.en.srt`) begin by themselves; others are dropped on the window. Old files with wrong letters are read correctly in most cases.

- **Subtitles**: which one, or none; **V** takes the next one, **Shift+V** hides them.
- **Second subtitles (above)** shows another language at the same time: good for learning.
- **Look of the subtitles** (Ctrl+Alt+E): font (all that this computer has), bold, italic, size, place, line height, outline, any color; a shadow and a box behind the text, each with a color and an opacity of its own, the box also with round corners. The most important things are in the menu **Subtitles**, too, and everything under **Settings → Subtitles**. Subtitles with a look of their own (`.ass`) keep it.
  Where there are no subtitles at the moment, two lines show how they will look. The field beside the list of colors opens a picker for any other color.
- When the controls lie over the picture (full screen, only the video, the layouts Island and Floating), the subtitles move above them and come down again with them.
- **G** and **H** move them in time. Or by ear: press **Shift+H** when you hear a sentence and **Shift+J** when you read it.

![The page "Subtitles" of the settings](../pictures/subtitle-page-en.webp)

**Subtitles → Find subtitles on the internet** opens a website for subtitles in your browser, with the name of the film: feliratok.eu, or another one that you write under **Settings → Subtitles**. ExoMotion itself asks nobody. Drop the file
that you have loaded on the video, or put it beside the film under the same name.

## Recording the screen

![The window of the recorder](../pictures/recorder-en.webp)

**File → Record the screen** (Ctrl+Alt+R). **Ctrl+Shift+F9** starts and stops it from everywhere.

| | |
|---|---|
| **What** | a screen, a part of it that you choose with the mouse, a window, or only the camera |
| **Sound** | everything that is heard, and the microphone. Together they are on the first track, and then each on one of its own, so that you can still change them later. The sound of only one program can be recorded on Windows. |
| **Quality** | small files, good, or very good; 30 or 60 pictures in a second |
| **Camera** | in the corner; drag it with the mouse, the wheel makes it larger or smaller |
| **With the mouse pointer**, **Show clicks** | a ring shows where you click |
| **Begins** | at once, or in a few seconds |
| **As MP4 at the end** | for programs that do not know MKV |

- The graphics card packs the video if it can, else the processor.
- The file is written every second: it can also be played after a power failure.
- Recordings are in the folder "ExoMotion" among your videos; **Folder** opens it.

**Afterwards**: ExoMotion can keep the last 1 to 30 minutes, and a button or **Ctrl+Shift+F10** saves them. It is off until you switch it on; what you do not save is deleted.

**Linux with Wayland**: the system asks what may be recorded. A part of a screen, the ring around clicks, the camera in the corner and the keys that work from everywhere are not there.

Recording needs ffmpeg. When it is missing, ExoMotion asks once and sets it up.

## Cutting

![Marking parts of a film](../pictures/cut-en.webp)

**File → Cut** (Ctrl+X) opens a bar below the picture. **I** marks where a part begins, **O** where it ends; there can be as many parts as you like. Each one can be played and taken away again. The original file is never changed.

- Usually nothing is packed again: that is quick and loses nothing, but a part begins at the key picture before it. The bar tells where that is.
- **Exactly to the picture** only packs the pictures around the cuts again.
- **All parts in one file** puts them together, else every part becomes a file.
- **Convert** hands the parts over to the window that converts.

Sound tracks, subtitles and chapters come along. The new file lies beside the old one and is called `NAME (cut).mkv`.

## Converting

![The window that converts](../pictures/convert-en.webp)

**File → Convert videos** (Ctrl+R): drop files or whole folders there, choose, press **Convert**.

- **Into**: MKV, MP4 or WebM, or only the sound as MP3, M4A or FLAC.
- **How the picture is packed**: H.265 (small and fine), H.264 (plays everywhere), AV1 (smallest, slow), the graphics card (quick, larger), or not at all.
- **CRF**: smaller is finer and makes a larger file; 20 to 28 is usual. **Keep fine details** smooths less.
- **Size**, **Find black bars and cut them off**, and what happens to the sound.
- **Try 10 seconds** shows how it will look and how large the file will be, before you wait for hours.

HDR stays HDR if you like, or becomes usual colors. x265 also keeps HDR10+ and Dolby Vision of the kinds 8 and 10, AV1 only such Dolby Vision. Other kinds of Dolby Vision are left out, and that is told.

The new file is called `NAME_q24.done.mkv`. What is there already is left out, so a folder can be gone on with later. You can pause, leave one file out, or stop.

## On a television

![Choosing a television](../pictures/cast-en.webp)

**Playback → Play on another device** (Ctrl+D) finds Chromecasts and televisions with DLNA in your network. Click one, and the video goes on there. The buttons and keys of ExoMotion then control the television; **On this computer** brings
the video back.

What the television does not know is converted while it plays; that needs ffmpeg. Subtitles go along. Only this one file is given out, only to this device.

If nothing is found: the device has to be switched on and in the same network, and a firewall may have to let ExoMotion through.

## From the phone

![The page of the remote control](../pictures/remote-en.webp)

**Settings → Remote control** is off until you switch on **Phones in my network may control ExoMotion**. Then there are several ways:

- **Apps for Kodi**: Kore or Yatse (Android), Official Kodi Remote or SYBU (iPhone).
- **Apps for VLC**: VlcFreemote, Wifi Remote Play (Android).
- **Apps for MPD**: M.A.L.P. (Android), MaximumMPD (iPhone).
- **A page for the browser of the phone** (Linux): read the picture with the camera of the phone.
- **KDE Connect** finds ExoMotion by itself, nothing has to be switched on.

Type the address, the port and the code that are shown there into the app. Only devices of your own network are answered. The apps for MPC-HC know no password, so they are off at first.

## Your own buttons and look

![The page "Appearance" of the settings](../pictures/appearance-en.webp)

**Settings → Appearance**

- **Light or dark**, or as the system.
- **Layout**: how the slider and the buttons lie. Besides the usual one there are seven: Line, Capsules, Center, Island, Side panel, Simple and Floating, where the buttons lie freely in the picture.
- **Skin**: 17 with other colors and icons. Every skin goes with every layout. More of them can be put into the folder of the skins ([how to make one](../skins.md)).
- **Icons**: usually those of the skin; those of another skin, or of ExoMotion itself, can be taken instead.
- **Colors**: every color of the skin can be changed, at any time: press its field and choose, or type it. The skin itself stays as it is, and **All back** undoes it. Each skin, and light and dark, have their own.

![Changing one color of a skin](../pictures/colours-en.webp)

![The seven layouts](../pictures/layouts.webp)

![Only the video, with the layout "Floating"](../pictures/floating-en.webp)

**Settings → Buttons**

![The page "Buttons" of the settings](../pictures/buttons-en.webp)

- Choose first which ones: the buttons that play, or the icon bar.
- Switch them on and off, and drag the rows to put them in order. **Add a line** puts a line between two groups.
- This counts for every layout and every skin. What does not fit into a narrow window is left out there.
- Below it is how the controls look over the picture: color, opacity, round corners, and whether they take the whole width.

## The settings, page by page

The field at the top left looks for a setting, a command or a plugin. Everything counts at once, there is nothing to confirm; **Esc** closes the window.

| Page | What is there |
|---|---|
| **General** | only one at a time; icon beside the clock, its look, and whether the program stays there when its window is closed; messages; size of the letters |
| **Appearance** | light or dark, language, icon of the program, layout, skin, its colors: [above](#your-own-buttons-and-look) |
| **Buttons** | the buttons and their order, menu bar, icon bar, look of the controls over the picture: [above](#your-own-buttons-and-look) |
| **Playback** | the rest of the folder, going on, music equally loud, amplifier |
| **Subtitles** | which ones begin by themselves, website for subtitles, and how they look: [above](#subtitles) |
| **Video** | who unpacks it, drawing the window with the processor, HDR |
| **System** | menu of the desktop and "Open with" |
| **Storage** | in which folders the settings and the data lie: [below](#where-is-everything) |
| **Keys** | every command with its keys: press **Change** and then the new key |
| **Status** | the programs that ExoMotion uses, whether they are missing or old, and a button that sets them up |
| **Plugins** | switches each plugin on and off, folder for more |
| a page for each plugin | what it can do, and its own settings |

![The page "Playback"](../pictures/playback-en.webp)

![The page "Video"](../pictures/video-en.webp)

![The page "System"](../pictures/system-en.webp)

![The page "Keys"](../pictures/keys-en.webp)

![The page "Status"](../pictures/status-en.webp)

### Plugins

![The page "Plugins"](../pictures/plugins-en.webp)

The recorder, cutting and converting, playing on other devices and the remote control are plugins of this project. They are on from the start and can be switched off. Each is a program of its own: if it
crashes, the video goes on.

**Example: film card** (Linux) is there for those who want to write a plugin. It is off; switched on, it shows name, folder and size of the film and where you are in it, and it can read the file to its end to see whether it is whole (**File → Plugins**).

Plugins of others are off until you switch them on. A plugin can do everything that you can do on this computer: take only those that you trust. How to write one: [for developers](../developer/en.md#a-first-plugin).

## Command line

```
exomotion                              opens the window
exomotion film.mkv                     plays a file
exomotion Series/ music.mp3 list.m3u8  several files, folders and lists
exomotion https://example.org/video    an address
exomotion --version                    tells the version
```

If ExoMotion is already open, the files open in that window. **Settings → General → One window** switches that off.

## Questions and answers

### How do I get a newer version?

![The About window](../pictures/about-en.webp)

**Help → About ExoMotion → Look for a newer version.** Only this button asks GitHub. The new version is loaded, checked and tried before it takes the place of the old one; if anything goes wrong, the old one stays.

### Does it send anything into the internet?

Only for what you ask it to do: opening an address, loading a program that is missing, looking for a newer version. There is no account and nothing is collected.

### Where is everything?

![The page "Storage" of the settings](../pictures/storage-en.webp)

| | Windows | Linux |
|---|---|---|
| Settings, your own skins and plugins | `%APPDATA%\exo\motion` | `~/.config/exo/motion` |
| What is remembered of the videos, programs that were loaded (yt-dlp, Deno, ffmpeg) | `%LOCALAPPDATA%\exo\motion` | `~/.local/share/exo/motion` |

New settings lie beside the program, in the folder `exo-data`; the place in the table counts when there are some already, or when nothing can be written beside the program. Under **Settings → Storage** you choose another place for each of the two: beside the program, so that its folder can be taken along whole, your folder for programs, or any other one. The change is made at the next start.

What an older version has left in `exomotion-data` or in `~/.config/exomotion` (`%APPDATA%\exomotion`) comes along at the first start. The old files stay until you delete them on that page.

Recordings and saved videos are among your videos in the folder "ExoMotion".

### The small package or the AppImage?

The AppImage has everything in it and runs without installing anything. The small one uses the Qt and mpv of your system: it looks like your other programs, and mpv is updated together with the system.

### On Linux a window says that it cannot start

It says what is missing, and can install it for you. If it says that the Qt of the system is too old: an update helps on Arch and its relatives; on Fedora, Debian and Ubuntu take the AppImage, which brings its own Qt.

### Windows warns at the first start

The program has no digital signature, because that costs money every year. The checksums on the page of the release tell whether you have the right file.

### Does it play protected DVDs or Blu-rays?

No. Discs are not supported.

### Something does not work

Please [tell us](https://github.com/JoeSz/ExoMotion/issues): which version (**Help → About ExoMotion**), which system, and what you did.
