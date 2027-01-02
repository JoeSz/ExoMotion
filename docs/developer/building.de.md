# ExoMotion: Bauen

Sprachen: [English](building.en.md) · [Magyar](building.hu.md) · Deutsch

Vom leeren System zum laufenden Programm. Jeder Befehl für Linux auf dieser Seite wurde auf einem frischen System ausgeführt (Version 0.27.0, Januar 2027). Was wo im Quellcode liegt, steht unter [Der Quellcode](code.de.md), alles andere für
Entwickler unter [Für Entwickler](de.md).

- [Was Sie brauchen](#was-sie-brauchen)
- [1. Die Pakete Ihres Systems](#1-die-pakete-ihres-systems)
- [2. Rust](#2-rust)
- [3. Der Quellcode](#3-der-quellcode)
- [4. Bauen und starten](#4-bauen-und-starten)
- [5. Testen](#5-testen)
- [6. Die fertigen Pakete](#6-die-fertigen-pakete)
- [Das Programm für Windows](#das-programm-für-windows)
- [Das AppImage](#das-appimage)
- [Wenn etwas nicht klappt](#wenn-etwas-nicht-klappt)

## Was Sie brauchen

| | Ubuntu 26.04 | Fedora 44 | Arch |
|---|---|---|---|
| Pakete des Systems | 2,3 GB | 1,9 GB | 2,0 GB |
| Rust und was es herunterlädt | 2,7 GB | 2,7 GB | 2,7 GB |
| der Ordner nach dem ersten Bauen | 8,7 GB | 6,8 GB | 6,8 GB |
| das erste Bauen | 1 min 45 s | 2 min 10 s | 2 min 5 s |

Die Zeiten gelten für einen PC mit 16 Threads und 16 GB Speicher; mit weniger dauert es entsprechend länger. Nach einer Änderung wird nur noch ExoMotion selbst neu gebaut. Mit den fertigen Paketen für beide Systeme wächst der Ordner auf
12 GB und mehr.

Das älteste System, auf dem wir es bauen, ist Debian 13 (Qt 6.8); auch die Veröffentlichungen entstehen dort.

## 1. Die Pakete Ihres Systems

Nur eines der drei:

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

Qt zeichnet das Fenster; die privaten Header-Dateien sind nötig, weil mpv in einen Teil des Qt-Fensters zeichnet. clang braucht ein Werkzeug, das C-Header liest. `mpv` und `ffmpeg` sind nur zum Starten nötig.

## 2. Rust

Das neueste stabile Rust, von der eigenen Seite; die Pakete der Distributionen sind oft zu alt:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. ~/.cargo/env
```

## 3. Der Quellcode

Zwei Ordner nebeneinander. `exocommon` enthält das Einstellungsfenster, die Menüs und die Skins aller Exo-Programme, und ExoMotion sucht es genau dort:

```bash
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoMotion.git
git -C exocommon checkout "$(sed -n 's/.*EXOCOMMON: //p' ExoMotion/.github/workflows/build.yml)"
cd ExoMotion
```

Der letzte Befehl holt den Stand von exocommon, mit dem diese Version gemacht wurde. Ohne ihn bekommen Sie den neuesten, und der kann schon anders sein.

## 4. Bauen und starten

```bash
export QMAKE=/usr/bin/qmake6
cargo build --workspace
target/debug/exomotion film.mkv        # irgendein Video
```

`QMAKE` sagt, welches Qt gemeint ist. Auf einem frischen System geht es auch ohne; es hilft dort, wo es auch ein altes Qt 5 gibt.

Jetzt spielt es ab. Aufnahme, Schneiden, Fernseher und Fernbedienung sind eigene Programme; ExoMotion sucht jedes neben sich in `plugins/NAME`, und die Skins in `skins`:

```bash
for p in recorder cutter cast remote example-film-card; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

Damit Ihre eigenen Einstellungen beim Ausprobieren bleiben, wie sie sind, geben Sie ihm andere: `EXOMOTION_SETTINGS=/tmp/probe.toml target/debug/exomotion`. Weitere solche Variablen stehen unter [Testen](de.md#testen).

## 5. Testen

```bash
cargo test --workspace
```

215 Tests, in etwa einer Minute. Sie brauchen weder Internet noch Bildschirm, und kein Video von Ihnen.

## 6. Die fertigen Pakete

Das Archiv für Linux und das für Windows, wie sie auf der Seite der Veröffentlichungen stehen. Beide entstehen unter Linux. Dazu noch einige Pakete (Ubuntu):

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 zip
rustup target add x86_64-pc-windows-gnu
```

Dann:

```bash
cargo build --release --workspace
cargo build --release --workspace --target x86_64-pc-windows-gnu
bash packaging/archives.sh out
```

Danach liegen in `out/` die Dateien `exomotion-VERSION-linux-x86_64.tar.gz` und `exomotion-VERSION-windows-x86_64.zip`, je etwa 25 MB. Das dauert weitere 6 Minuten. Was auf einem neuen System gebaut ist, läuft nicht auf einem älteren: Deshalb kommen die Veröffentlichungen von Debian 13.

## Das Programm für Windows

Es wird unter Linux gebaut, mit MinGW: die Schritte oben. Auf einem PC mit Windows ist deshalb ein Ubuntu in [WSL](https://learn.microsoft.com/windows/wsl/install) der einfachste Weg; dort gilt der Teil für Ubuntu, und die fertige `.zip` ist für Windows selbst.
Arbeiten Sie im eigenen Ordner von Linux, nicht unter `/mnt/c`: Dort dauert es viel länger.

Die exe startet auch ohne libmpv und bietet dann an, es zu holen. Oder Sie legen eine `libmpv-2.dll` daneben.

Das Bauen direkt unter Windows, ohne Linux, ist nicht erprobt. Wenn es Ihnen gelingt, [schreiben Sie uns](https://github.com/JoeSz/ExoMotion/issues).

## Das AppImage

`packaging/appimage.sh` packt das Programm mit Qt, mpv und ffmpeg in eine Datei. Es rechnet mit den Ordnern von Debian 13; der Anfang der Datei sagt, was anderswo anzugeben ist. Die Schritte von GitHub, mit allen Paketen beim Namen, stehen in
[.github/workflows/build.yml](../../.github/workflows/build.yml). Wenn Sie nur die Dateien möchten: GitHub baut sie alle auch in Ihrem eigenen Fork, bei jedem Push (**Actions → Build → Artifacts**).

## Wenn etwas nicht klappt

| Was gemeldet wird | Warum, und was hilft |
|---|---|
| `failed to load manifest for dependency 'exocommon'` | der Ordner `exocommon` liegt nicht neben `ExoMotion`: [3. Der Quellcode](#3-der-quellcode) |
| `failed to run custom build command for 'wayland-sys'` (oder ein anderer Name, der auf `-sys` endet) | das Entwicklungspaket dieser Bibliothek fehlt, hier `libwayland-dev`. Die Zeilen darunter nennen die Bibliothek |
| git zeigt, dass sich `Cargo.lock` geändert hat | `exocommon` hat einen anderen Stand als den, der zu dieser Version gehört: der Befehl mit `checkout` unter [3. Der Quellcode](#3-der-quellcode), danach `git checkout Cargo.lock` |
| `install: cannot stat 'target/release/exomotion'` (oder die `.exe`) | `packaging/archives.sh` möchte beide Systeme: zuerst die beiden `cargo build --release` |
| Das Fenster öffnet sich, sagt aber, dass mpv fehlt | das Paket mit libmpv: `libmpv2` (Ubuntu), `mpv-libs` (Fedora), `mpv` (Arch) |
| Aufnahme, Schneiden oder die Skins fehlen | sie wurden nicht neben das Programm kopiert: das Ende von [4. Bauen und starten](#4-bauen-und-starten) |

Etwas anderes? [Schreiben Sie uns](https://github.com/JoeSz/ExoMotion/issues), mit dem System und dem ersten `error`, der gezeigt wird; was danach kommt, ist oft nur eine Folge davon.
