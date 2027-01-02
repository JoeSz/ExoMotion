The settings have a new window, the other windows look like it, and ExoMotion says what is wrong when it cannot start.

**New**
- **Settings** in the window that all Exo programs share: one line for each thing with a short explanation, a field that looks for settings, commands and plugins, and buttons that are put in order by dragging
- **Colors of your own:** every color of a skin can be changed at any time, for light and dark; the skin itself stays as it is. The icons can be those of another skin
- **Linux:** when Qt is missing or too old, a window says so, tells what helps on your system, and can install what is missing
- **All other windows and panels** (recorder, converter, cutting, picture, sound, subtitles, About ...) have the same controls as the settings, in the colors of the skin
- **Icon beside the clock:** the one that all Exo programs share, in one color that fits the system, or colored. If you want, the program stays there when its window is closed (Settings → General): a video waits then, music goes on. With the icon there is always only one ExoMotion
- **Size of the letters:** 10 to 24, for texts, buttons and menus
- **Storage:** two folders, for the settings and for the data, and you choose where each of them lies (Settings → Storage): beside the program, so that it can be taken along whole, in your own folder, or anywhere else. What is there today comes along by itself
- **Menus** with icons and a soft shadow, in the colors of the skin, on Linux and on Windows
- **Subtitles:** every font of the computer in a list, bold, italic, and any color; two lines show the look where the film has no subtitles
- **Subtitles, more:** line height, a shadow and a box behind the text, each with its own color and opacity, the box with round corners; all of it on a page of its own in the settings, in a small panel over the picture, and the most important things in the menu
- **Subtitles and controls:** in full screen the subtitles move above the controls while these are seen
- **Controls in full screen:** a button puts them across the whole width at the lower edge, another one sets their look: color, opacity, round corners. The button for full screen says there that it leads out of it
- **The menu of the right mouse button** has all of Video, Audio and Subtitles: size, aspect ratio, cutting, zoom, output
- **A double click on the volume** gives 100 %
- **A start page** as in ExoImageViewer: a field to drop a video on, or to click
- **Aspect ratio** and **cut to a ratio** while watching (Shift+A, Shift+C): 16:9, 4:3, 2.35:1 and others; the file stays as it is
- **Improve the picture** (W) while watching, as in ExoImageViewer: natural, wow, or for a dark film. The graphics card measures every picture; the file stays as it is
- **Video track:** when a file has several pictures, you choose one (Video → Video track)
- **An example of a plugin**, the film card, is among the others on Linux, switched off, for those who want to write one; and new pages tell how ExoMotion is built and what its source code looks like
- **Media and codec information** in a window of their own (Ctrl+Shift+I, Ctrl+J), to mark and to copy
- **Where you are in the film** is written in its picture when you jump, and the volume when you change it, in the look of the subtitles
- **The title that is written in a film** stands in the title bar, not the name of the file
- **The name of an icon** is shown while the mouse stands on it
- **Undo** when something was taken out of the list

**Changed**
- **Subtitles from the internet:** the entry in the menu opens a website in the browser, with the name of the film: feliratok.eu, or another one that you choose under Settings → Subtitles. The search at OpenSubtitles.com is gone for now

**Mended**
- **Subtitles on Linux:** on systems with a font for Arabic, "!" was too small and "/" in the time too large. Now all letters and signs come out of one font
- The pointer of the mouse stayed over the picture. Now it goes away after two seconds, in a window, too, while a video plays
- One notch of a mouse wheel changed the volume up to eight times on Linux. Now it is one step
- The slider beside the time moved a little every second. Now the time always has the same room
- **Audio → Output** had every device several times, once for each sound system. Now it has each once, with a short name; the others are one menu further
- On Windows the end of a long menu was cut off in a low window. Now a menu may hang out of the window, as in other programs
- When mpv was missing, the icon bar stayed empty, the buttons and the layout were not those of the settings, and the settings and "About" did not open. Now all of that works, and only what plays is gray until mpv is there
- What was switched in the menu (Dolby Digital and DTS as they are, other 5.1 sound into Dolby Digital, the rest of the folder) went back to the old value with the next change in the settings

**Not tried on real devices yet**: Windows outside of Wine, HDR on an HDR monitor, televisions, the recorder on Wayland. Please [tell us](https://github.com/JoeSz/ExoMotion/issues) what does not work.
The program for Windows is not signed, so Windows may warn at the first start.

Guide: [English](https://github.com/JoeSz/ExoMotion/blob/main/docs/guide/en.md) · [Magyar](https://github.com/JoeSz/ExoMotion/blob/main/docs/guide/hu.md) · [Deutsch](https://github.com/JoeSz/ExoMotion/blob/main/docs/guide/de.md)
