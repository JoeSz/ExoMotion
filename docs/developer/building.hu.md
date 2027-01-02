# ExoMotion: lefordítás

Nyelvek: [English](building.en.md) · Magyar · [Deutsch](building.de.md)

Egy üres rendszertől a futó programig. Az oldal minden linuxos parancsa friss rendszeren lefutott (0.27.0-s változat, 2027. január). Hogy a forrásokban mi hol van, [A forráskód](code.hu.md) oldalon olvasható, a többi fejlesztői tudnivaló a
[Fejlesztőknek](hu.md) oldalon.

- [Ami kell hozzá](#ami-kell-hozzá)
- [1. A rendszer csomagjai](#1-a-rendszer-csomagjai)
- [2. Rust](#2-rust)
- [3. A források](#3-a-források)
- [4. Lefordítás és indítás](#4-lefordítás-és-indítás)
- [5. Tesztelés](#5-tesztelés)
- [6. A kész csomagok](#6-a-kész-csomagok)
- [A windowsos program](#a-windowsos-program)
- [Az AppImage](#az-appimage)
- [Ha valami nem megy](#ha-valami-nem-megy)

## Ami kell hozzá

| | Ubuntu 26.04 | Fedora 44 | Arch |
|---|---|---|---|
| a rendszer csomagjai | 2,3 GB | 1,9 GB | 2,0 GB |
| a Rust, és amit letölt | 2,7 GB | 2,7 GB | 2,7 GB |
| a mappa az első fordítás után | 8,7 GB | 6,8 GB | 6,8 GB |
| az első fordítás | 1 perc 45 mp | 2 perc 10 mp | 2 perc 5 mp |

Az idők egy 16 szálas, 16 GB memóriás gépen mért értékek; kevesebb szállal arányosan tovább tart. Egy módosítás után már csak maga az ExoMotion fordul újra. A két rendszerre szóló kész csomagokkal a mappa 12 GB-ra vagy többre nő.

A legrégebbi rendszer, amelyen fordítjuk, a Debian 13 (Qt 6.8); a kiadások is ott készülnek.

## 1. A rendszer csomagjai

A három közül csak az egyik kell:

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

Az ablakot a Qt rajzolja; a privát fejlécek azért kellenek, mert az mpv a Qt ablakának egy részébe rajzol. A clang egy olyan eszköznek kell, amely C fejlécfájlokat olvas. Az `mpv` és az `ffmpeg` csak a futtatáshoz kell.

## 2. Rust

A legújabb stabil Rust, a saját oldaláról; a disztribúciók csomagja sokszor túl régi:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. ~/.cargo/env
```

## 3. A források

Két mappa egymás mellett. Az `exocommon` az összes Exo program beállítóablakát, menüit és skinjeit tartalmazza, és az ExoMotion pontosan ott keresi:

```bash
git clone https://github.com/JoeSz/exocommon.git
git clone https://github.com/JoeSz/ExoMotion.git
git -C exocommon checkout "$(sed -n 's/.*EXOCOMMON: //p' ExoMotion/.github/workflows/build.yml)"
cd ExoMotion
```

Az utolsó parancs az exocommonnak azt az állapotát veszi elő, amellyel ez a változat készült. Nélküle a legújabbat kapod, az pedig már más lehet.

## 4. Lefordítás és indítás

```bash
export QMAKE=/usr/bin/qmake6
cargo build --workspace
target/debug/exomotion film.mkv        # bármilyen videó
```

A `QMAKE` mondja meg, melyik Qt-ről van szó. Friss rendszeren nélküle is megy; ott segít, ahol egy régi Qt 5 is van.

Most már lejátszik. A felvevő, a vágó, a tévék és a távvezérlés önálló programok; az ExoMotion mindegyiket maga mellett, a `plugins/NÉV` mappában keresi, a skineket pedig a `skins` mappában:

```bash
for p in recorder cutter cast remote example-film-card; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

Ha azt szeretnéd, hogy próbálgatás közben a saját beállításaid megmaradjanak, adj neki másikat: `EXOMOTION_SETTINGS=/tmp/proba.toml target/debug/exomotion`. A többi ilyen változó a [Tesztelés](hu.md#tesztelés) részben van.

## 5. Tesztelés

```bash
cargo test --workspace
```

215 teszt, körülbelül egy perc. Nem kell hozzájuk internet, képernyő, sem saját videó.

## 6. A kész csomagok

A linuxos és a windowsos csomag, ahogy a kiadások oldalán van. Mindkettő Linuxon készül. Ehhez még néhány csomag kell (Ubuntu):

```bash
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 zip
rustup target add x86_64-pc-windows-gnu
```

Aztán:

```bash
cargo build --release --workspace
cargo build --release --workspace --target x86_64-pc-windows-gnu
bash packaging/archives.sh out
```

Utána az `out/` mappában van az `exomotion-VÁLTOZAT-linux-x86_64.tar.gz` és az `exomotion-VÁLTOZAT-windows-x86_64.zip`, egyenként kb. 25 MB. Ez további 6 perc. Ami új rendszeren fordul, az régebbin nem fut: ezért készülnek a kiadások Debian 13-on.

## A windowsos program

Linuxon fordul, MinGW-vel: a fenti lépésekkel. Windowsos gépen ezért a legegyszerűbb egy Ubuntu a [WSL-ben](https://learn.microsoft.com/windows/wsl/install); ott az ubuntus rész érvényes, a kész `.zip` pedig már magának a Windowsnak való.
A Linux saját mappájában dolgozz, ne a `/mnt/c` alatt: ott sokkal tovább tart.

Az exe libmpv nélkül is elindul, és felajánlja a letöltését. Vagy tegyél mellé egy `libmpv-2.dll` fájlt.

A közvetlenül Windowson, Linux nélkül végzett fordítást még nem próbáltuk. Ha neked sikerül, [írd meg](https://github.com/JoeSz/ExoMotion/issues).

## Az AppImage

A `packaging/appimage.sh` egyetlen fájlba csomagolja a programot a Qt-vel, az mpv-vel és az ffmpeggel. A Debian 13 mappáira számít; a fájl eleje írja le, mit kell máshol megadni. A GitHub lépései, az összes csomag nevével, a
[.github/workflows/build.yml](../../.github/workflows/build.yml) fájlban vannak. Ha csak a kész fájlok kellenek: a GitHub a saját forkodban is elkészíti mindet minden feltöltéskor (**Actions → Build → Artifacts**).

## Ha valami nem megy

| Mit ír ki | Miért, és mi segít |
|---|---|
| `failed to load manifest for dependency 'exocommon'` | az `exocommon` mappa nincs az `ExoMotion` mellett: [3. A források](#3-a-források) |
| `failed to run custom build command for 'wayland-sys'` (vagy más, `-sys` végű név) | hiányzik annak a könyvtárnak a fejlesztői csomagja, itt a `libwayland-dev`. Az alatta lévő sorok megnevezik a könyvtárat |
| a git szerint megváltozott a `Cargo.lock` | az `exocommon` nem abban az állapotban van, amelyik ehhez a változathoz tartozik: a `checkout` parancs a [3. A források](#3-a-források) részből, utána `git checkout Cargo.lock` |
| `install: cannot stat 'target/release/exomotion'` (vagy az `.exe`) | a `packaging/archives.sh` mindkét rendszert kéri: előbb a két `cargo build --release` |
| Megnyílik az ablak, de azt írja, hogy hiányzik az mpv | a libmpv csomagja: `libmpv2` (Ubuntu), `mpv-libs` (Fedora), `mpv` (Arch) |
| Nincs meg a felvevő, a vágó vagy a skinek | nem lettek a program mellé másolva: a [4. Lefordítás és indítás](#4-lefordítás-és-indítás) vége |

Más a baj? [Írd meg](https://github.com/JoeSz/ExoMotion/issues), a rendszer nevével és az első `error` sorral; ami utána jön, az sokszor csak a következménye.
