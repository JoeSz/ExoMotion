# Making a skin

Languages: English · [Magyar](skins.hu.md) · [Deutsch](skins.de.md)

A skin changes the colors and the icons of the program. It is a folder with a file `skin.toml` and, if you like, a folder `icons`. There is no
program in it, only colors and pictures. ExoImageViewer, ExoImageBrowser and ExoMotion read the same format, so one skin works in all three.

The program looks for such folders in `skins` beside its settings file (**Settings → Appearance → Open folder**) and in `skins` beside the program. If both
have a folder of the same name, the one beside the settings file is taken. The skin is chosen in **Settings → Appearance**.

```
skins/
  midnight/
    skin.toml
    icons/
      document-open.svg
      media-playback-start.svg
```

### Or one zip file

`skins/midnight.zip` works like the folder `skins/midnight`: put `skin.toml` and `icons` into a zip file and give away that one file. Nobody has to
unpack it, the program reads it as it is and writes nothing to the disk. The files may be at the top of the zip or all inside one folder.
If there is a folder of the same name beside it, the folder is taken. So while you make a skin, or to change one, work in the folder.
A zip file may have up to 64 MB, and none with a password.

## skin.toml

```toml
api = 1
name = "Midnight"
names = { hu = "Éjkék", de = "Nachtblau" }   # the name in other languages

[dark]                    # with a dark system; [light] with a light one
window = "#141a26"        # the background of the windows
text   = "#e6ebf5"
field  = "#0e131c"        # lists and text fields
button = "#1f2838"        # buttons and raised areas
accent = "#4c8dff"        # what is chosen, links
border = "#2b3547"
canvas = "#0a0e15"        # around the picture or the video

[icons]
one-color = true          # all icons of the skin are drawn in the color of the text
```

- **Everything but `api` and `name` can be left out.** A color or an icon that is missing stays as it is without a skin.
- With `[light]` and `[dark]` the program follows its setting "Light or dark". With only one of them it always has that one.
- With neither of them the skin only changes icons.
- Colors are written `#rrggbb`. The text on `accent` is black or white, whichever can be read better.
- In full screen it stays black around the video, whatever `canvas` says.
- A key that the program does not know is ignored. A skin with an `api` that is too new is not used, and the settings say so.

On Linux the buttons, fields and menus take the colors of the skin, too. On Windows and macOS they keep the light or dark colors of the system, and
everything else takes those of the skin.

## Icons

Every icon is an SVG file of its own in `icons`, at most 1 MB. **The name of the file decides which icon it replaces.** A file that is missing or
damaged is no problem: the program takes its own icon.

**The icons of a Linux icon set (Papirus, Breeze, Adwaita …) can be copied as they are**, the program knows their usual names:

- Copy the files themselves, without folders. The sets have a folder for each size; 22 or 24 is right: `cp -L /usr/share/icons/Papirus/22x22/actions/*.svg icons/`,
  the folders and drives are in `places` and `devices`. `-L` copies the pictures and not the links that many of them are.
- Files that the program does not know do no harm.
- If the icons of the set are all gray, write `one-color = true`, or they can hardly be seen on dark windows.
- A name may end in `-symbolic`, as with GNOME. If there are both, the one without it is taken.
- Mind the license of the set if you pass the skin on.

The icons are shown between 16 and 48 pixels, so draw them on a square of 24 or 32 and leave out small details.

With `one-color = true` only the form of the icons counts: they are drawn in the color of the text, light on dark and dark on light.

The icons of ExoMotion:

| File (without `.svg`) | Where | Also taken |
|---|---|---|
| `audio-volume-high` | volume | `audio-volume-medium`, `audio-volume` |
| `audio-volume-muted` | the sound is off | |
| `audio-x-generic` | music without a cover | `music` |
| `document-open` | open | |
| `document-save` | save the list | |
| `list-add` | add to the list | |
| `media-playback-pause` | pause | |
| `media-playback-start` | play | |
| `media-playback-stop` | stop | |
| `media-playlist-repeat` | repeat the list | `media-repeat-all` |
| `media-playlist-repeat-song` | repeat one file | `media-playlist-repeat-one`, `media-repeat-single` |
| `media-playlist-shuffle` | shuffle | `media-shuffle` |
| `media-seek-backward` | back a few seconds | |
| `media-seek-forward` | forward a few seconds | |
| `media-skip-backward` | previous file | |
| `media-skip-forward` | next file | |
| `only-picture` | only the video, without bars | `video-x-generic` |
| `pencil` | change | `edit-rename` |
| `view-fullscreen` | full screen | |
| `view-restore` | leaving full screen | |
| `view-media-playlist` | show the list | `view-list-details`, `view-list` |
| `view-refresh` | look again | |
| `window-close` | close, take away | `dialog-close` |
| `color-picker` | brightness and colors | `color-select` |
| `draw-text` | subtitles | `insert-text` |
| `edit-find` | look for subtitles | `magnifier` |
| `media-record` | record the screen | |
| `screenshot-all-monitors` | save the picture | `applets-screenshooter`, `camera-photo` |
| `settings` | settings | `settings-configure`, `configure`, `preferences-system` |
| `transform-crop` | cut | `image-crop` |
| `show-menubar` | the menu bar | `application-menu`, `show-menu`, `open-menu` |
| `folder` | open a folder | `folder-video`, `folder-videos` |

The settings window shows line icons in the color of the text with every skin. A skin that wants others there brings them under these names: `page-general`, `page-look`, `page-toolbar`, `page-keys`, `page-playback`, `page-subtitles`, `page-storage`, `page-video`, `page-system`, `page-status`, `page-plugins`, `page-record`, `page-cut`, `page-cast`, `page-remote`, `page-other`.

The colors can also be changed by the user in the settings. That is kept in the settings of the program (`[own-colors."FOLDER".dark]`), never in the files of the skin.

Whatever a skin does not bring comes from the icons of ExoMotion itself: the colored ones of Papirus, or, with `one-color = true` and in the layouts "Simple" and "Floating", plain ones in the color of the text. The logo of the program is not replaced.

## Trying it

1. **Settings → Appearance → Open folder**, and make a folder with a name of its own there. (An update replaces the skins that came with the program,
   so change a copy of them.)
2. **Look again** reads the list and the chosen skin anew, also after you have changed a file.
3. If something is wrong in `skin.toml`, the reason stands below the list.
