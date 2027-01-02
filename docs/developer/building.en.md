# ExoMotion: building

Languages: English · [Magyar](building.hu.md) · [Deutsch](building.de.md)

From an empty system to a program that runs. Every command for Linux on this page was run on a fresh system (version 0.27.0, January 2027). What lies where in the sources is in [The source code](code.en.md), the rest for developers in
[For developers](en.md).

- [What you need](#what-you-need)
- [1. The packages of your system](#1-the-packages-of-your-system)
- [2. Rust](#2-rust)
- [3. The sources](#3-the-sources)
- [4. Build and start](#4-build-and-start)
- [5. Test](#5-test)
- [6. The finished packages](#6-the-finished-packages)
- [The program for Windows](#the-program-for-windows)
- [The AppImage](#the-appimage)
- [When something goes wrong](#when-something-goes-wrong)

## What you need

| | Ubuntu 26.04 | Fedora 44 | Arch |
|---|---|---|---|
| packages of the system | 2.3 GB | 1.9 GB | 2.0 GB |
| Rust and what it downloads | 2.7 GB | 2.7 GB | 2.7 GB |
| the folder after building once | 8.7 GB | 6.8 GB | 6.8 GB |
| building for the first time | 1 min 45 s | 2 min 10 s | 2 min 5 s |

The times are those of a PC with 16 threads and 16 GB of memory; with fewer it takes correspondingly longer. After a change only ExoMotion itself is built again. With the finished packages for both systems the folder grows to 12 GB and more.

The oldest system that it is built on is Debian 13 (Qt 6.8); the releases come from there.

## 1. The packages of your system

Only one of the three:

**Ubuntu 26.04**

```bash
sudo apt update
sudo apt install build-essential clang curl git pkg-config qt6-base-dev qt6-base-private-dev qt6-svg-dev qt6-wayland libfontconfig-dev libxkbcommon-dev libwayland-dev libmpv2 ffmpeg
```

**Fedora 44**

```bash
sudo dnf install gcc-c++ clang curl git pkgconf-pkg-config qt6-qtbase-devel qt6-qtbase-private-devel qt6-qtsvg-devel qt6-qtwayland fontconfig-devel libxkbcommon-devel mpv-libs ffmpeg-free
```

**Arch**

```bash
sudo pacman -Syu --needed base-devel clang curl git pkgconf qt6-base qt6-svg qt6-wayland mpv ffmpeg
```

Qt draws the window; the private headers are needed because mpv draws into a part of Qt's window. clang is needed by a tool that reads C headers. `mpv` and `ffmpeg` are only needed for running.

## 2. Rust

The newest stable Rust, from its own page; the packages of a distribution are often too old:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. ~/.cargo/env
```

## 3. The sources

Two folders beside each other. `exocommon` has the settings window, the menus and the skins of all Exo programs, and ExoMotion looks for it exactly there:

```bash
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoMotion.git
git -C exocommon checkout "$(sed -n 's/.*EXOCOMMON: //p' ExoMotion/.github/workflows/build.yml)"
cd ExoMotion
```

The last command takes the state of exocommon that this version was made with. Without it you get the newest one, which may already have changed.

## 4. Build and start

```bash
export QMAKE=/usr/bin/qmake6
cargo build --workspace
target/debug/exomotion film.mkv        # any video
```

`QMAKE` tells which Qt is meant. On a fresh system it works without it, too; it helps where there is also an old Qt 5.

Now it plays. Recorder, cutter, televisions and the remote control are programs of their own; ExoMotion looks for each in `plugins/NAME` beside itself, and for the skins in `skins`:

```bash
for p in recorder cutter cast remote example-film-card; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

So that your own settings stay as they are while you try things out, give it others: `EXOMOTION_SETTINGS=/tmp/try.toml target/debug/exomotion`. More of these variables are in [Testing](en.md#testing).

## 5. Test

```bash
cargo test --workspace
```

215 tests, in about a minute. They need neither the internet nor a screen, and no video of yours.

## 6. The finished packages

The archive for Linux and the one for Windows, as they are on the page of the releases. Both are made on Linux. Once more packages (Ubuntu):

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 zip
rustup target add x86_64-pc-windows-gnu
```

Then:

```bash
cargo build --release --workspace
cargo build --release --workspace --target x86_64-pc-windows-gnu
bash packaging/archives.sh out
```

Afterwards `out/` has `exomotion-VERSION-linux-x86_64.tar.gz` and `exomotion-VERSION-windows-x86_64.zip`, about 25 MB each. It takes another 6 minutes. What is built on a new system does not run on an older one: that is why the releases come from Debian 13.

## The program for Windows

It is built on Linux, with MinGW: the steps above. On a PC with Windows the simplest way is therefore an Ubuntu in [WSL](https://learn.microsoft.com/windows/wsl/install); there it is the chapter for Ubuntu, and the finished `.zip` is for Windows itself.
Work in the home folder of Linux, not below `/mnt/c`: there it takes much longer.

The exe starts without libmpv and then offers to get it. Or put a `libmpv-2.dll` beside it.

Building on Windows itself, without Linux, has not been tried. If you get it to work, [tell us](https://github.com/JoeSz/ExoMotion/issues).

## The AppImage

`packaging/appimage.sh` packs the program with Qt, mpv and ffmpeg into one file. It counts on the folders of Debian 13; the top of the file says what has to be set elsewhere. The steps that GitHub takes, with every package by name, are in
[.github/workflows/build.yml](../../.github/workflows/build.yml). If you only want the files: GitHub builds all of them in your own fork, too, with every push (**Actions → Build → Artifacts**).

## When something goes wrong

| What is said | Why, and what helps |
|---|---|
| `failed to load manifest for dependency 'exocommon'` | the folder `exocommon` is not beside `ExoMotion`: [3. The sources](#3-the-sources) |
| `failed to run custom build command for 'wayland-sys'` (or another name that ends in `-sys`) | the development package of that library is missing, here `libwayland-dev`. The lines below it name the library |
| git shows that `Cargo.lock` has changed | `exocommon` is in another state than the one that belongs to this version: the command with `checkout` in [3. The sources](#3-the-sources), then `git checkout Cargo.lock` |
| `install: cannot stat 'target/release/exomotion'` (or the `.exe`) | `packaging/archives.sh` wants both systems: first the two `cargo build --release` |
| The window opens, but says that mpv is missing | the package with libmpv: `libmpv2` (Ubuntu), `mpv-libs` (Fedora), `mpv` (Arch) |
| The recorder, the cutter or the skins are not there | they have not been copied beside the program: the end of [4. Build and start](#4-build-and-start) |

Something else? [Write to us](https://github.com/JoeSz/ExoMotion/issues), with the system and the first `error` that is shown; what follows it is often only a consequence.
