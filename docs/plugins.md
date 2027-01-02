# Writing a plugin

Languages: English · [Magyar](plugins.hu.md) · [Deutsch](plugins.de.md)

A plugin adds entries to **File → Plugins**. It is a folder with a file `plugin.toml` and a program or a library, as in ExoImageViewer.
ExoMotion looks for such folders in `plugins` beside its settings file (**Settings → Plugins → Open folder**)
and in `plugins` beside the program. Every plugin is off until the user switches it on; only those of this project are on from the start.

| | `program` | `library` |
|---|---|---|
| What it is | a program of its own | a `.so`, `.dll` or `.dylib` that is loaded into ExoMotion |
| If it crashes | only the action fails | ExoMotion ends, too |
| Languages | any | any with a C interface |

Both examples in the folder [plugins](../plugins) (`example-film-card`, `example-library`) are one of each kind: the program shows a card of the film and checks whether its file can be read to the end, the library tells name and place. They are a single source file each. `example-film-card` is also in the downloads for Linux, switched off: **Settings → Plugins → Example: film card**. To build one yourself (in the folder of ExoMotion, on Linux):

```bash
cd plugins/example-library                                # the library: nothing but rustc is needed
rustc --edition 2021 -O --crate-type cdylib -o example-library.so example-library.rs
cd ../.. && cargo build --release -p example-film-card      # the program: target/release/example-film-card
```

Put the file that comes out of it together with the `plugin.toml` of the example into a folder of its own below the one that **Settings → Plugins → Open folder** shows, press **Look again** there, and switch it on. On Windows the library is called
`example-library.dll` and the program `example-film-card.exe`.

## plugin.toml

```toml
api = 2                     # of a library: 1
type = "program"            # or "library"
name = "Cover finder"
names = { de = "Coversuche", hu = "Borítókereső" }      # the name in other languages, if there are any
about = "Finds the cover of the music."                 # one sentence; abouts = { ... } as above
version = "0.1.0"
file = "cover-finder"       # .exe, .so, .dll or .dylib is added per system
systems = ["linux"]         # only if it does not work everywhere: "windows", "linux", "macos"

[[action]]
id = "find"
label = "Find the cover"    # the text in the menu; labels = { ... } for other languages
input = "file"              # what is open now; or "none"
```

## A program

It reads messages from its standard input and writes messages to its standard output, in the same form as the plugins of ExoImageViewer. A message is
one line with one JSON object, always in UTF-8 (also on Windows, where some languages choose something else by themselves). Its kind is in the field
`type`. Write the output at once (flush).

What is not a message, a `type` that is not known and fields that are not known are left out, by both sides: so a later version can say more. The
standard output is only for messages; everything else belongs to the standard error.

| From ExoMotion | |
|---|---|
| `{"type":"run","action":"find","path":"/a/b.mkv","position":12.5}` | do this; the position is in seconds, `path` is empty when nothing is open |
| `{"type":"cancel"}` | stop, the result is not wanted any more; after two seconds the program is ended |

| From the program | |
|---|---|
| `{"type":"progress","value":0.5}` | from 0 to 1 |
| `{"type":"text","text":"..."}` | a result that is shown in a window |
| `{"type":"file","path":"/a/c.png"}` | a result that is opened |
| `{"type":"done"}` | everything is told |
| `{"type":"failed","reason":"..."}` | shown to the user |
| `{"type":"cancelled"}` | after `cancel` |

When the input ends, ExoMotion does not need the program any more.

## A library

The two functions and the structures are in [exomotion_plugin.h](exomotion_plugin.h); [example-library.rs](../plugins/example-library/example-library.rs) has both of them.

## A recorder

A program with a part `[recorder]` records the screen. The window belongs to ExoMotion. The only one so far is [plugins/recorder](../plugins/recorder); this part may
still change.

All messages are in [talk_recorder.rs](../src/talk_recorder.rs), which both sides are compiled with.

| From ExoMotion: `type` | Fields |
|---|---|
| `sources` | `without`: a process whose windows are not told |
| `microphones` | |
| `cameras` | `ffmpeg` |
| `show-camera`, `hide-camera` | `ffmpeg`, `id`, `inside` (a source): in a small window at its corner |
| `select-area` | lets the user choose a part of a screen |
| `find-way` | `ffmpeg`, `source`: which way works best here? |
| `start` | `ffmpeg`, `way`, `coder`, `source`, `sounds`, `pointer`, `clicks`, `fps`, `quality` (0 to 2), `mp4`, `path`, `keep` (not 0: only so many of the last minutes are kept) |
| `pause`, `go-on`, `stop` | `stop` finishes the file, nothing is thrown away (with `keep`: what was not saved is gone) |
| `save` | `path`: the last minutes into this file, and the keeping goes on |

| From the program: `type` | Fields |
|---|---|
| `sources` | `sources`: a list, each with its `name`; the screens first |
| `microphones` | `microphones`: a list with `id` and `name` |
| `cameras` | `cameras`: a list with `id` and `name` |
| `no-camera` | `reason`: it cannot be shown (any more) |
| `area` or `no-area` | `source` |
| `way` or `no-way` | `way`, `coder` |
| `progress` | `seconds`, `bytes`, `lost` (pictures) |
| `paused`, `goes-on` | |
| `silent` | `text`: a track without sound, and why |
| `recorded` or `failed` | `path` or `reason`: the end |
| `saved` or `not-saved` | `path` or `reason`, after `save` |
| `ended` | after `stop`, with `keep` |

A source is `{"kind":"screen","handle":1,"x":0,"y":0,"width":1920,"height":1080}`, the same with `area`, `{"kind":"window","handle":1,"process":2}`, or
`{"kind":"camera","id":"..."}`.
A sound is `{"name":"...","kind":"computer"}`, `{"name":"...","kind":"program","process":2}` or `{"name":"...","kind":"microphone","id":"..."}`.

When the input ends while it records, it finishes the file and ends then.

## The cutter

A program with a part `[cutter]` cuts and converts. The bar and the window belong to ExoMotion. The only one so far is [plugins/cutter](../plugins/cutter); this part
may still change. All messages are in [talk_cutter.rs](../src/talk_cutter.rs).

| From ExoMotion: `type` | Fields |
|---|---|
| `tools` | `ffmpeg`, `ffprobe`: always first |
| `look` | `paths` (files and folders), `below` (also the folders in them) |
| `keys` | `path`, `parts`: where would they begin without packing again? |
| `cut` | `path`, `parts` (each `{"from":1.5,"to":3.0}`), `exact`, `together`, `word` (for the name), `otherwise` (a folder, if nothing can be written beside the file) |
| `convert` | `jobs` (each with `path`, and `parts` if not everything), `wishes`, `trial` (only so many seconds from the middle), `otherwise` |
| `pause`, `go-on`, `skip`, `cancel` | go past the work that is being done |

| From the program: `type` | Fields |
|---|---|
| `looked`, at last `looked-all` | `path`, `about` |
| `keys` | `path`, `begins`: one for every part |
| `progress` | `number` (which file, from 0), `value`, `all` (both from 0 to 1), `speed`, `left` (seconds; negative: not known yet), `bytes` (how large it will probably be) |
| `paused`, `goes-on` | |
| `file` | `number`, `end` (`done`, `skipped`, `failed`), `path`, `reason`, `notes`, `before`, `after` (bytes) |
| `finished` | everything of the last `look`, `cut` or `convert` is over |

When the input ends it stops at once; the file that is not complete is deleted.

## Other devices, and the remote control

Two more special programs of this project, with a part `[cast]` and `[remote]` in their `plugin.toml`. Their messages are in
[talk_cast.rs](../src/talk_cast.rs) and [talk_remote.rs](../src/talk_remote.rs); they may still change.

- [plugins/cast](../plugins/cast) finds Chromecasts and televisions (DLNA) in the own network, gives them the file that is played, and tells how far
  they are. Only this file is given out, only to this device, under a random address; what the device does not know is converted by ffmpeg while it plays.
- [plugins/remote](../plugins/remote) tells what is pressed on a phone. It only answers devices of the own network, and usually only with a code. The ways in
  (`ways` in the message `start`), each can be switched off:
  - `kodi` (port 8080, `POST /jsonrpc`): the playing part of Kodi's JSON-RPC, over HTTP with a password. The library is empty; TCP 9090 is not offered, because it knows no password.
  - `vlc` (port 8080, `/requests/status.xml`, `playlist.xml`, also as `.json`): the web interface of VLC. `browse` is empty and `in_play` does nothing: no files are shown or opened.
  - `mpd` (port 6600): the text protocol of the Music Player Daemon, with `password` and `idle`. The queue is the list of ExoMotion.
  - `mpc` (port 13579): the web interface of MPC-HC. It knows no password, so it is off until it is wanted.
  - `page` (port 8010, not on Windows): a page of its own for the browser of the phone, with a QR code.

  If a port is taken, one of the next three is used; `opened` tells which. Requests from web pages of other places are refused.
