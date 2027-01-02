# ExoMotion: the source code

Languages: English · [Magyar](code.hu.md) · [Deutsch](code.de.md)

For somebody who opens the sources for the first time: what lies where, what happens between the start and the picture, who owns what, and where to begin with a change. A short overview is in [For developers](en.md), how to
build it in [Building](building.en.md).

- [The folders](#the-folders)
- [From the start to the picture](#from-the-start-to-the-picture)
- [A click, and what becomes of it](#a-click-and-what-becomes-of-it)
- [The main types](#the-main-types)
- [The threads](#the-threads)
- [The files one by one](#the-files-one-by-one)
- [Where do I begin?](#where-do-i-begin)

Three things to know first:

- **The program is a library.** `src/main.rs` is only the file that is clicked; the program is `src/lib.rs`. On Linux the small file loads the library while it runs, so that there is somebody to speak when Qt is missing.
- **mpv plays, and it has its own state.** The program gives orders and listens. What the window shows is what mpv has told, not what was asked of it. (The volume and "mute" are the exception: they are counted on at once, because the wheel is faster
  than mpv.)
- **The first lines of every file say what it is for.** When this page and a file do not agree, the file is right.

## The folders

| Folder | What is in it |
|---|---|
| `src/` | the work, one file for each subject. Apart from `app.rs` hardly anything here knows of the window |
| `src/app/` | what connects the window and the work: one file for each window or subject |
| `src/picture/` | how the picture of mpv gets into the window: one way for Linux, one for the others |
| `src/starter/` | the message window for when Qt or another library is missing (Linux) |
| `src/media_keys/` | the media keys: one file for Linux, one for Windows |
| `ui/` | the windows, in the language of [Slint](https://docs.slint.dev); `ui/icons/` has the icons |
| `plugins/` | the plugins that come with the program, each a program of its own, and two examples |
| `lang/` | the translations; they are built into the program |
| `docs/` | the user guide, the pages for developers, and how to write plugins and skins |
| `packaging/` | what makes the archives and the AppImage, and the text of the next release (`notes.md`) |
| `.github/workflows/` | what GitHub does with every push |
| `../exocommon` | a repository of its own beside this one: the settings window, menus, controls and skins of all Exo programs |

`build.rs` turns the `.slint` files into Rust, puts the translations in, and on Linux compiles the few lines of C++ that Qt needs.

## From the start to the picture

1. **`src/main.rs`** is started. On Linux `src/starter.rs` loads `exomotion.app` (the library) and calls `exomotion_main`. If that fails, it says what is missing and offers to install it.
2. **`main` in `src/lib.rs`** reads the settings. If ExoMotion is already running, `src/one_instance.rs` hands the files to that one, and this one ends.
3. **`run` in `src/app.rs`** makes the window (`MainWindow`, out of `ui/main.slint`) and starts mpv: `Player::start` in `src/player.rs`. libmpv is loaded there by `src/mpv.rs`. Without libmpv the window opens anyway and says so.
4. **`picture::attach`** connects mpv and the window. On Linux (`src/picture/qt.rs`) a `QOpenGLWidget` lies below the controls, and mpv draws into it. Elsewhere (`src/picture/gl.rs`) mpv draws into the window of Slint just before Slint draws its
   controls over it.
5. `run` makes the **`App`**, which has everything from now on, and connects every callback of the window with it. It opens the files of the command line and starts a timer.
6. mpv opens the file and decodes it, if possible on the graphics card. Whenever a picture is ready it asks for a redraw, and the picture appears.
7. Meanwhile the thread "mpv events" writes into `State` what mpv tells. **Ten times a second** the timer calls `App::refresh`: it copies the state and sets the properties of the window.

At the end `run` stores what has to be kept: first where the video was left and the settings, then everything else.

HDR on an HDR monitor is the exception to step 4: no window of ours can give it out. In full screen the picture moves into a window of mpv, and mpv also draws the bar there (`src/hdr.rs`, `src/app/hdr.rs`, `src/drawn_bar.rs`).

## A click, and what becomes of it

"Cut off black bars", from the menu or with the key C:

```mermaid
flowchart LR
    menu["ui/main.slint<br>menu: root.act(Act.black-bars)"] --> act
    key["ui/main.slint<br>a key is pressed"] --> keys["src/keys.rs<br>which command is that?"] --> act["src/app.rs<br>App::act(Act)"]
    act --> subject["src/app/watching.rs<br>what it means"] --> player["src/player.rs<br>order for mpv"] --> mpv["src/mpv.rs<br>libmpv"]
    mpv -->|thread of mpv| state["State"] -->|ten times a second| refresh["App::refresh<br>properties of the window"]
```

Every command is a value of `Act`, which is declared in `ui/bar.slint`. Menus, buttons, keys and the remote control all end in the same function, `App::act`. So a command has to be written only once.

## The main types

| Type | File | What it is, and who has it |
|---|---|---|
| `App` | `src/app.rs` | everything that belongs to the running program. There is one, on the thread of the window, shared as `Rc<App>` by the callbacks. Its parts are in `Cell` and `RefCell`. The functions are spread over `src/app/*.rs` |
| `MainWindow` | `ui/main.slint` | the window. `App` only has a weak reference to it; `run` owns it |
| `Player` | `src/player.rs` | the orders for mpv. `Arc<Player>`, because the thread of mpv uses it, too |
| `State` | `src/player.rs` | what is played: file, position, volume, tracks … `Player` has it behind a lock, `player.state()` gives a copy |
| `Mpv` | `src/mpv.rs` | the connection to libmpv, the only place that calls its functions. It belongs to `Player` |
| `Settings` | `src/settings.rs` | `settings.toml`. Every field has a usual value, so that older and newer files can be read |
| `Memory`, `Memo` | `src/memory.rs` | what is remembered of every video: one SQLite file; `Memo` is one video in it |
| `Look` | `src/look.rs` | how the picture is shown; `options()` makes the options of mpv out of it. It is stored in the `Memo` |
| `SubtitleLook` | `src/subtitles.rs` | the same for the subtitles |
| `Playlist` | `src/playlist.rs` | the list and its order. It knows neither mpv nor the window |
| `Act`, `Command` | `ui/bar.slint`, `src/keys.rs` | what can be done, and with which keys |
| `Plugin`, `Worker` | `src/plugins.rs` | a plugin that was found, and one that is running |

Most of `src/` is written so that it can be tested without a window and without mpv: `Look` only gives names and values, `Playlist` only numbers. The tests are at the end of each file.

## The threads

| Thread | What it does |
|---|---|
| the one of the window | everything in `src/app.rs` and `src/app/`. **It must never wait**: not for a file, not for the network, not for mpv |
| "mpv events" (`src/player.rs`) | waits for news of mpv and writes them into `State` |
| "subtitles" (`src/painter.rs`) | draws the subtitles that have a box. It may ask mpv how wide a line is, and mpv takes its time |
| "previews" (`src/preview.rs`) | a second, small mpv for the picture over the slider; only when the mouse was there |
| for a moment | files of a folder, downloads, recognizing a video, fonts, other programs (`std::thread::spawn` where it is needed) |

A thread that is ready hands over its result in one of two ways: through a channel that the timer looks into, or with `upgrade_in_event_loop`, which runs something on the thread of the window. mpv has threads of its own as well; of those only
the events arrive here.

## The files one by one

### `src/`: playing

| File | What it does |
|---|---|
| `player.rs` | the state for the window and the orders for mpv. The largest one; what mpv tells arrives in `State::take` |
| `mpv.rs` | libmpv: loading, orders, events, drawing. All `unsafe` calls to mpv are here |
| `load_mpv.rs` | Windows: gets libmpv and ffmpeg when the user presses the button |
| `decoder.rs` | who unpacks the video: graphics card or processor |
| `look.rs` | size, zoom, turning, colors, aspect ratio |
| `improve.rs`, `improve.glsl` | "Improve the picture": a program for the graphics card |
| `noise.rs` | less noise, in the same way |
| `hdr.rs`, `drawn_bar.rs`, `shapes.rs` | real HDR in a window of mpv: whether it is possible, the bar that is drawn there, and our icons as drawings for mpv |
| `sound.rs` | equalizer, channels, quiet and loud parts, Dolby Digital for an amplifier |
| `tracks.rs` | tracks, chapters and sound devices, and their names for the menus |
| `subtitles.rs`, `painter.rs`, `fonts.rs` | how subtitles look, those that the program draws itself, the fonts |
| `preview.rs` | the small picture over the slider |
| `info.rs`, `media.rs` | the panel and the window with information about the file |
| `files.rs`, `playlist.rs` | files, folders, lists (m3u); order, repeating, shuffling |
| `memory.rs` | what is remembered of every video |
| `web.rs`, `live.rs` | addresses and yt-dlp; saving a stream |

### `src/`: the program around it

| File | What it does |
|---|---|
| `lib.rs`, `main.rs`, `starter.rs` | the start, see above |
| `settings.rs` | the settings and where files lie |
| `keys.rs`, `wheel.rs` | keys and the wheel of the mouse |
| `toolbar.rs` | the buttons: which there are, and which of them fit |
| `one_instance.rs` | a second start hands over its files |
| `integrate.rs` | the menu of the desktop and "Open with" |
| `media_keys.rs`, `hotkey.rs`, `hotkey_x11.rs`, `notify.rs` | media keys, a key that works everywhere, messages of the desktop |
| `setup.rs`, `update.rs`, `unzip.rs` | getting other programs, and a newer version of this one |
| `plugins.rs` | finding, starting and ending plugins |
| `talk.rs`, `talk_*.rs` | the messages between the program and its plugins. Both sides are compiled with these files |
| `small_http.rs` | a little HTTP for the plugins that are talked to from the own network |

### `src/app/`: the window and the work

| File | What it connects |
|---|---|
| `../app.rs` | the start, `act` with all commands, `refresh` |
| `watching.rs` | the video that is open: going on where it was left, look, tracks, bookmarks, single pictures |
| `list.rs` | the playlist, and what comes at the end of a file |
| `panels.rs` | the panels for sound and subtitles, and where the subtitles are |
| `bar.rs`, `skins.rs`, `tray.rs` | the buttons, the skin, the icon beside the clock |
| `options.rs`, `storage.rs` | the settings: what can be set, page by page. The window itself is in exocommon |
| `media.rs`, `about.rs`, `setup.rs` | the windows for information, "About", and the question before something is installed |
| `web.rs`, `subtitle_search.rs` | addresses, saving videos, the page "Status"; the website for subtitles |
| `system.rs` | media keys, orders from outside, what to do without mpv |
| `hdr.rs` | the picture in the window of mpv: when it goes there and comes back |
| `plugins.rs` | plugins of others: their actions and pages |
| `recorder.rs`, `cutter.rs`, `cast.rs`, `remote.rs` | the four plugins that come with the program, one file for each |

### `ui/`: the windows

| File | What is seen |
|---|---|
| `main.slint` | the main window with its menus. The menus Video, Audio and Subtitles are there twice, in the menu bar and for the right mouse button; a test compares them |
| `controls.slint`, `bar.slint` | the slider and the buttons of the usual layout; `Act` |
| `layouts.slint` | the other seven layouts |
| `controls_look.slint`, `counter.slint` | what lies behind the controls over the picture; the time |
| `flat_slider.slint`, `jump_slider.slint`, `icon_button.slint`, `parts.slint` | small parts |
| `picture.slint`, `panels.slint` | the panels for picture, sound, subtitles, televisions |
| `playlist.slint`, `start_page.slint`, `cutter.slint` | the list, the page when nothing is open, the bar for cutting |
| `recorder.slint`, `converter.slint`, `media.slint`, `plugins.slint`, `setup.slint`, `about.slint` | windows of their own |
| `settings.slint` | only the texts of the settings |
| `theme.slint` | colors and icons of all windows |
| `words.slint` | texts that the Rust side needs |

### `plugins/`

Each folder has a `plugin.toml`, and `main.rs` reads messages from the program and answers them.

| Folder | What it does | The larger files |
|---|---|---|
| `recorder/` | records the screen | `plan.rs` what ffmpeg is told (only words, well tested), `recording.rs` one recording, `last_minutes.rs` keeping what was just seen, `linux/` everything that is different there |
| `cutter/` | cuts and converts | `cut.rs`, `convert.rs`, `probe.rs` what is in a file, `run.rs` ffmpeg and its progress |
| `cast/` | plays on Chromecasts and televisions | `chromecast.rs`, `dlna.rs`, `search.rs` finds them, `serve.rs` gives out the file |
| `remote/` | the remote control | one file for each kind of app: `kodi.rs`, `vlc.rs`, `mpd.rs`, `mpc.rs`; `own_page.rs` the page for a browser |
| `example-film-card/`, `example-library/` | the two kinds of plugins, as short as possible | a single file each |

## Where do I begin?

| I want to … | Look here |
|---|---|
| … add a command | `Act` in `ui/bar.slint` → `COMMANDS` in `src/keys.rs` (name and key; the number of entries stands above the list) → its name in `command` in `ui/words.slint` → what it does in `App::act` in `src/app.rs`. Into a menu: `ui/main.slint` |
| … add a slider for the picture | a field in `Look` with a usual value and its option in `options()` (`src/look.rs`) → `LookValues` and the panel in `ui/picture.slint` → `take_look` and `values` in `src/app/watching.rs` |
| … show something else that mpv knows | its name in `DETAILS` in `src/player.rs`, then `state.detail("name")` |
| … add a setting | a field in `Settings` (`src/settings.rs`), then a line on its page in `src/app/options.rs` |
| … remember something for each video | `Memo` in `src/memory.rs`. Older versions have to be able to read the database, so new things get a table of their own |
| … change a text | `@tr("…")` in `ui/`, and the same English text in `lang/*/LC_MESSAGES/exomotion.po` |
| … change how the recorder or the cutter calls ffmpeg | `plugins/recorder/plan.rs`, `plugins/cutter/convert.rs`; the tests beside it show the whole command |
| … teach the remote control another app | a new file beside `plugins/remote/kodi.rs` |
| … change the settings window, the menus or the skins | in [exocommon](https://github.com/JoeSz/exocommon), for all Exo programs at once |
| … do something without touching the program | [a plugin](../plugins.md) |

To see what mpv is told while you try something: `EXOMOTION_MPV_LOG=/tmp/mpv.log`. Before sending a change: [Testing](en.md#testing) and [Changing the program](en.md#changing-the-program).
