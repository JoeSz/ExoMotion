# Writing a plugin

A plugin adds entries to **File → Plugins**. It is a folder with a file `plugin.toml` and a program or a library, as in ExoImageViewer.
ExoMotion looks for such folders in `plugins` beside its settings file (**Settings → Plugins → Open folder**)
and in `plugins` beside the program. Every plugin is off until the user switches it on; only those of this project are on from the start.

| | `program` | `library` |
|---|---|---|
| What it is | a program of its own | a `.so`, `.dll` or `.dylib` that is loaded into ExoMotion |
| If it crashes | only the action fails | ExoMotion ends, too |
| Languages | any | any with a C interface |

Both examples in the folder [plugins](../plugins) (`example-program`, `example-library`) do the same, one of each kind. They are a single source file each.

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

The two functions and the structures are in [exomotion_plugin.h](exomotion_plugin.h).

## A recorder

A program with a part `[recorder]` records the screen. The window belongs to ExoMotion. The only one so far is [plugins/recorder](../plugins/recorder); this part may
still change.

All messages are in [talk_recorder.rs](../src/talk_recorder.rs), which both sides are compiled with.

| From ExoMotion: `type` | Fields |
|---|---|
| `sources` | `without`: a process whose windows are not told |
| `microphones` | |
| `select-area` | lets the user choose a part of a screen |
| `find-way` | `ffmpeg`, `source`: which way works best here? |
| `start` | `ffmpeg`, `way`, `coder`, `source`, `sounds`, `pointer`, `clicks`, `fps`, `quality` (0 to 2), `mp4`, `path` |
| `pause`, `go-on`, `stop` | `stop` finishes the file, nothing is thrown away |

| From the program: `type` | Fields |
|---|---|
| `sources` | `sources`: a list, each with its `name`; the screens first |
| `microphones` | `microphones`: a list with `id` and `name` |
| `area` or `no-area` | `source` |
| `way` or `no-way` | `way`, `coder` |
| `progress` | `seconds`, `bytes`, `lost` (pictures) |
| `paused`, `goes-on` | |
| `silent` | `text`: a track without sound, and why |
| `recorded` or `failed` | `path` or `reason`: the end |

A source is `{"kind":"screen","handle":1,"x":0,"y":0,"width":1920,"height":1080}`, the same with `area`, or `{"kind":"window","handle":1,"process":2}`.
A sound is `{"name":"...","kind":"computer"}`, `{"name":"...","kind":"program","process":2}` or `{"name":"...","kind":"microphone","id":"..."}`.

When the input ends while it records, it finishes the file and ends then.
