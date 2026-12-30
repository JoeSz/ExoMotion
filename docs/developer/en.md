# ExoMotion: for developers

Languages: English · [Magyar](hu.md) · [Deutsch](de.md)

How the program is built, how to run and test it, and how to add something: a plugin, a skin, a language, or a change of the program itself. What the program does for its users is in the
[user guide](../guide/en.md).

| I want to … | Read |
|---|---|
| … add a function without touching the program | [A first plugin](#a-first-plugin), then [Writing a plugin](../plugins.md) |
| … change colours and icons | [Making a skin](../skins.md) (no programming) |
| … translate it into my language | [Texts and languages](#texts-and-languages) |
| … build it, or change the program itself | [Building](#building) and everything after it |
| … report a fault | [Faults and proposals](#faults-and-proposals) |

## The parts

The program is written in Rust, its windows in [Slint](https://slint.dev), and [mpv](https://mpv.io) plays the videos. There is no browser in it. On Linux Qt draws the buttons and lists, on Windows Slint itself.

```mermaid
flowchart LR
    ui["ui/*.slint<br>the windows"] <--> app["src/app.rs, src/app/<br>connects windows and work"]
    app --> work["src/<br>the work, without windows"]
    work --> mpv["libmpv<br>loaded while it runs"]
    mpv --> picture["src/picture/<br>the picture below the controls"]
    app <-->|JSON lines| plugins["plugins/<br>programs of their own"]
    plugins --> ffmpeg["ffmpeg"]
```

| Folder | What is in it |
|---|---|
| `ui/` | the windows; `main.slint` is the main one, `words.slint` has the texts that are used from Rust, `layouts.slint` the seven layouts, `theme.slint` colours and icons |
| `src/app.rs`, `src/app/` | what happens when something is clicked: one file for each window or subject |
| `src/` | the work itself, one file for each subject: `player.rs` the orders for mpv, `memory.rs` what is remembered, `keys.rs`, `web.rs`, `update.rs` … The first lines of every file say what it is for. |
| `src/picture/` | how the picture of mpv gets into the window: `qt.rs` on Linux, `gl.rs` on Windows |
| `src/main.rs`, `src/starter.rs` | only the small file that is clicked. On Linux it loads the program itself (a library, `plugins/exomotion.app` in the archive) when it runs, so that it can still say something when Qt is missing or too old |
| `plugins/` | the plugins that come with the program, and two examples |
| `../exocommon` | the settings window and the skins, the same for all Exo programs: [a repository of its own](https://github.com/JoeSz/exocommon). What can be set is listed in `src/app/options.rs` |
| `lang/` | the translations |
| `docs/` | the user guide, these pages, how to write plugins and skins |
| `packaging/` | the scripts that make the archives and the AppImage |

### How a video gets onto the screen

1. `src/mpv.rs` loads libmpv when the program starts. If it is missing, the window can still say so and get it.
2. `src/player.rs` gives mpv its orders and hears from a thread of its own what happens. The window reads this state ten times a second.
3. mpv draws with its render interface into the window, below the controls: into a `QOpenGLWidget` on Linux, before Slint draws on Windows.
4. HDR on an HDR monitor is the exception: our window cannot give it out. In full screen the picture then goes into a window of mpv, and mpv also draws the bar there (`src/hdr.rs`, `src/drawn_bar.rs`).

**Nothing slow runs on the thread of the window.** Files, networks and other programs have threads of their own.

### How the plugins work with it

Recording, cutting, televisions, the remote control and subtitles from the internet are programs of their own. ExoMotion starts them and both sides write JSON, one message in each line. The messages are in `src/talk_*.rs`, which both sides are
compiled with. If a plugin crashes, the video goes on; if ExoMotion ends while a recording runs, the recorder still finishes its file.

### Other programs

ffmpeg, yt-dlp and Deno are not in the packages. `src/setup.rs` gets them after one question: from the packages of the system, or from the pages of their projects, with the checksum that the project publishes.

## Building

You need a current stable Rust ([rustup](https://rustup.rs)). On Linux also Qt 6 with its private headers and a C++ compiler; libmpv is only needed for running.

Arch Linux:

```bash
sudo pacman -S --needed rustup base-devel clang pkgconf qt6-base qt6-svg qt6-wayland mpv ffmpeg
rustup default stable
git clone https://github.com/JoeSz/exocommon.git        # the settings window, beside ExoMotion
git clone https://github.com/JoeSz/ExoMotion.git
cd ExoMotion
QMAKE=/usr/bin/qmake6 cargo build --workspace
target/debug/exomotion film.mkv
```

Debian 13 and the program for Windows: every step is in [.github/workflows/build.yml](../../.github/workflows/build.yml), with all packages by name. The program for Windows is built on Linux, too, with `--target x86_64-pc-windows-gnu`
and MinGW.

The plugins are built together with the program, but it looks for each in `plugins/NAME` beside itself, together with its `plugin.toml`, and for the skins in `skins`:

```bash
for p in recorder cutter cast remote subtitles; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

The finished archives are made by `packaging/archives.sh FOLDER` after `cargo build --release --workspace`, the AppImage by `packaging/appimage.sh`.

Finding subtitles needs a key of your own for [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) in the file `opensubtitles.key` beside `Cargo.toml`. Everything else works without it.

## Testing

```bash
cargo test --workspace                                      # all tests
cargo test --lib keys                                         # only those with this word in their name
cargo clippy --workspace --all-targets -- -D warnings       # must say nothing
cargo fmt --all
```

- The tests stand at the end of the file they belong to. No test needs the internet or a video of somebody: servers are imitated.
- The test marked `ignored` needs the files of a real release; the reason stands beside it.

Useful while trying things out:

| Variable | What it does |
|---|---|
| `EXOMOTION_SETTINGS=FILE` | other settings than your own; plugins, skins and what is remembered are then beside this file, too |
| `EXOMOTION_MPV=FILE` | this libmpv |
| `EXOMOTION_MPV_LOG=FILE` | everything that mpv tells, also each of our orders |
| `EXOMOTION_MPV_OPTIONS="a=b c=d"` | more options for mpv |
| `EXOMOTION_TRY_VERSION=0.1.0` | the look for a newer version believes that this is an old one |

## A first plugin

A plugin can be written in any language. This one is in Python, for Linux, and tells how large the open file is.

1. **Settings → Plugins → Open folder.** Make a folder `file-size` there.
2. Put a file `plugin.toml` into it:

   ```toml
   api = 2
   type = "program"
   name = "File size"
   about = "Tells how large the open file is."
   version = "1.0.0"
   file = "file-size"

   [[action]]
   id = "size"
   label = "How large is it?"
   input = "file"
   ```

3. And beside it the program `file-size`, which has to be executable (`chmod +x file-size`):

   ```python
   #!/usr/bin/env python3
   import json, os, sys

   def say(**message):
       print(json.dumps(message), flush=True)

   for line in sys.stdin:
       message = json.loads(line)
       if message["type"] == "run":
           size = os.path.getsize(message["path"]) / 1_000_000
           say(type="text", text=f"{os.path.basename(message['path'])}: {size:.1f} MB")
           say(type="done")
   ```

4. **Look again**, switch it on, open a video, and choose **File → Plugins → How large is it?**

![The new plugin has answered](../pictures/plugin-en.webp)

Every message, and the second kind of plugin (a library that is loaded into the program), is in **[Writing a plugin](../plugins.md)**. The folders [plugins/example-program](../../plugins/example-program) and
[plugins/example-library](../../plugins/example-library) can be taken as a start; both are a single source file.

![The page of the plugins](../pictures/plugins-en.webp)

## Skins

A skin is a folder, or a zip file, with a `skin.toml` and, if you like, some icons: colours and pictures, no program. The same skin works in ExoImageViewer, ExoImageBrowser and ExoMotion. The icons of a Linux icon set can be copied as they are.
Everything about it: **[Making a skin](../skins.md)**.

## Texts and languages

The texts in the sources are English (`@tr("…")` in `ui/*.slint`). The translations are in `lang/LANGUAGE/LC_MESSAGES/exomotion.po` and are built into the program.

A new language:

1. Copy `lang/de` to `lang/CODE` (two letters) and translate the `msgstr` lines. `{}` stands for something that is put in; it has to stay.
2. Translate the text `en` with the two letters of your language: from it the program knows which subtitles to take first.
3. Add the name of the language to the list in `ui/settings.slint` and its letters to `LANGUAGES` in `src/settings.rs`. If there is a guide in your language, too, `show_guide` in `src/app/about.rs` opens it.
4. Names of keys that are written differently (Ctrl, Strg) are in `shown` in `src/keys.rs`.
5. Build it, and look at the settings and the menus: long words must not be cut off.

In the texts Hungarian says "te", German says "Sie". This guide and the pages for developers have the same chapters in every language.

## Changing the program

- Explain why in a comment when the code alone does not tell it; comments are English.
- Nothing is ever written over a file of the user. New files get a name of their own, and what is not complete is deleted.
- Nothing goes to the internet unless the user has asked for it.
- An older settings file has to be read by a newer program, and the other way round: new fields have a usual value.
- `cargo fmt`, clippy and the tests have to pass; GitHub tries all of it on every push.

## Releases

1. The new version into `Cargo.toml`, what is new into `packaging/notes.md`.
2. Push `main` and wait until the build is green.
3. Push the tag `vVERSION`. GitHub then builds the archives and the AppImage on Debian 13, tries them, and makes the release with their checksums.

## Faults and proposals

On the [page for issues](https://github.com/JoeSz/ExoMotion/issues). Helpful are:

- the version (**Help → About ExoMotion**) and the system, on Linux also X11 or Wayland and which package
- what you did, what happened, and what you expected
- for a picture that is broken: what **Settings → Video** says under "Now", and whether it is the same with the processor
- after a crash the file `crash.txt` beside the settings (Linux `~/.config/exomotion`, Windows `%APPDATA%\exomotion`)

Please do not attach films that belong to somebody else.
