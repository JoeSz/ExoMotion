# ExoMotion: fejlesztőknek

Nyelvek: [English](en.md) · Magyar · [Deutsch](de.md)

Hogyan épül fel a program, hogyan futtatható és tesztelhető, és hogyan bővíthető: bővítménnyel, skinnel, új nyelvvel vagy magának a programnak a módosításával. Hogy mit tud a felhasználóinak, az a
[használati útmutatóban](../guide/hu.md) van.

| Azt szeretném … | Itt van leírva |
|---|---|
| … hogy új funkciója legyen, a program módosítása nélkül | [Az első bővítmény](#az-első-bővítmény), aztán [Bővítmény írása](../plugins.hu.md) |
| … hogy más színei és ikonjai legyenek | [Skin készítése](../skins.hu.md) (programozás nélkül) |
| … lefordítani a saját nyelvemre | [Szövegek és nyelvek](#szövegek-és-nyelvek) |
| … lefordítani a forráskódot vagy módosítani a programot | [Fordítás](#fordítás) és ami utána jön |
| … hibát jelenteni | [Hibák és javaslatok](#hibák-és-javaslatok) |

## A részei

A program Rustban készült, az ablakai [Slintben](https://slint.dev), a videókat pedig az [mpv](https://mpv.io) játssza le. Nincs benne böngésző. A gombokat és a listákat Linuxon a Qt, Windowson maga a Slint rajzolja.

```mermaid
flowchart LR
    ui["ui/*.slint<br>az ablakok"] <--> app["src/app.rs, src/app/<br>összeköti az ablakokat és a munkát"]
    app --> work["src/<br>a munka, ablakok nélkül"]
    work --> mpv["libmpv<br>futás közben töltődik be"]
    mpv --> picture["src/picture/<br>a kép a kezelőszervek alatt"]
    app <-->|JSON-sorok| plugins["plugins/<br>önálló programok"]
    plugins --> ffmpeg["ffmpeg"]
```

| Mappa | Mi van benne |
|---|---|
| `ui/` | az ablakok; a `main.slint` a főablak, a `words.slint`-ben a Rustból használt szövegek vannak, a `layouts.slint`-ben a hét elrendezés, a `theme.slint`-ben a színek és az ikonok |
| `src/app.rs`, `src/app/` | mi történik, ha rákattintanak valamire: ablakonként vagy témánként egy fájl |
| `src/` | maga a munka, témánként egy fájl: `player.rs` az mpv-nek szóló utasítások, `memory.rs` amit megjegyez, `keys.rs`, `web.rs`, `update.rs` … Minden fájl első sorai megmondják, mire való. |
| `src/picture/` | hogyan kerül az mpv képe az ablakba: `qt.rs` Linuxon, `gl.rs` Windowson |
| `src/main.rs`, `src/starter.rs` | csak az a kis fájl, amire kattintasz. Linuxon ez tölti be magát a programot (egy könyvtár, az archívumban `plugins/exomotion.app`), ezért akkor is tud szólni, ha a Qt hiányzik vagy túl régi |
| `plugins/` | a programmal jövő bővítmények és két példa |
| `../exocommon` | a beállítások ablaka és a skinek, minden Exo programban ugyanaz: [külön tároló](https://github.com/JoeSz/exocommon). Hogy mi állítható be, azt a `src/app/options.rs` sorolja fel |
| `lang/` | a fordítások |
| `docs/` | a használati útmutató, ezek az oldalak, a bővítmények és skinek leírása |
| `packaging/` | a csomagokat és az AppImage-et készítő szkriptek |

### Hogyan kerül egy videó a képernyőre

1. Az `src/mpv.rs` a program indulásakor betölti a libmpv-t. Ha hiányzik, az ablak akkor is meg tudja mondani, és be tudja szerezni.
2. Az `src/player.rs` adja az mpv-nek az utasításokat, és egy külön szálról tudja meg, mi történik. Az ablak ezt az állapotot másodpercenként tízszer olvassa ki.
3. Az mpv a render felületével rajzol az ablakba, a kezelőszervek alá: Linuxon egy `QOpenGLWidget`-be, Windowson a Slint rajzolása előtt.
4. A HDR-monitoron lejátszott HDR a kivétel: a mi ablakunk azt nem tudja kiadni. Teljes képernyőn a kép ilyenkor az mpv saját ablakába megy, és ott a sávot is az mpv rajzolja (`src/hdr.rs`, `src/drawn_bar.rs`).

**Az ablak szálán semmi lassú nem fut.** A fájloknak, a hálózatnak és a többi programnak saját szála van.

### Hogyan működnek együtt vele a bővítmények

A felvétel, a vágás, a tévé, a távvezérlés és az internetes felirat önálló programok. Az ExoMotion indítja el őket, és mindkét fél JSON-t ír, soronként egy üzenetet. Az üzenetek a `src/talk_*.rs` fájlokban vannak, és mindkét fél ezekkel
fordul. Ha egy bővítmény összeomlik, a videó megy tovább; ha az ExoMotion felvétel közben áll le, a felvevő akkor is befejezi a fájlját.

### Más programok

Az ffmpeg, a yt-dlp és a Deno nincs a csomagokban. Az `src/setup.rs` egyetlen kérdés után beszerzi őket: a rendszer csomagjai közül, vagy a saját projektjük oldaláról, a projekt által közzétett ellenőrzőösszeggel.

## Fordítás

Friss, stabil Rust kell hozzá ([rustup](https://rustup.rs)). Linuxon Qt 6 is a privát fejlécfájljaival és egy C++-fordító; a libmpv csak a futtatáshoz kell.

Arch Linux:

```bash
sudo pacman -S --needed rustup base-devel clang pkgconf qt6-base qt6-svg qt6-wayland mpv ffmpeg
rustup default stable
git clone https://github.com/JoeSz/exocommon.git        # a beállítások ablaka, az ExoMotion mellé
git clone https://github.com/JoeSz/ExoMotion.git
cd ExoMotion
QMAKE=/usr/bin/qmake6 cargo build --workspace
target/debug/exomotion film.mkv
```

Debian 13 és a windowsos program: minden lépés a [.github/workflows/build.yml](../../.github/workflows/build.yml) fájlban van, az összes csomag nevével. A windowsos program is Linuxon fordul, a `--target x86_64-pc-windows-gnu`
kapcsolóval és MinGW-vel.

A bővítmények a programmal együtt fordulnak, de a program mindegyiket maga mellett, a `plugins/NÉV` mappában keresi, a `plugin.toml` fájljával együtt, a skineket pedig a `skins` mappában:

```bash
for p in recorder cutter cast remote subtitles; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

A kész csomagokat a `packaging/archives.sh MAPPA` készíti a `cargo build --release --workspace` után, az AppImage-et a `packaging/appimage.sh`.

A feliratkereséshez saját kulcs kell az [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) oldalról, a `Cargo.toml` melletti `opensubtitles.key` fájlba. Minden más enélkül is működik.

## Tesztelés

```bash
cargo test --workspace                                      # minden teszt
cargo test --lib keys                                         # csak azok, amelyeknek a nevében ez a szó van
cargo clippy --workspace --all-targets -- -D warnings       # semmit nem írhat ki
cargo fmt --all
```

- A tesztek annak a fájlnak a végén vannak, amelyikhez tartoznak. Egyik teszthez sem kell internet vagy valakinek a videója: a szervereket utánozzák.
- Az `ignored` jelű teszthez egy igazi kiadás fájljai kellenek; az ok ott áll mellette.

Próbálgatáshoz hasznosak:

| Változó | Mit csinál |
|---|---|
| `EXOMOTION_SETTINGS=FÁJL` | a sajátod helyett ezek a beállítások; a bővítmények, a skinek és amit a program megjegyez, szintén e mellett a fájl mellett vannak |
| `EXOMOTION_MPV=FÁJL` | ez a libmpv |
| `EXOMOTION_MPV_LOG=FÁJL` | minden, amit az mpv mond, a mi utasításaink is mind |
| `EXOMOTION_MPV_OPTIONS="a=b c=d"` | további beállítások az mpv-nek |
| `EXOMOTION_TRY_VERSION=0.1.0` | az új változat keresése azt hiszi, hogy ez egy régi |

## Az első bővítmény

Bővítmény bármilyen nyelven írható. Ez Pythonban van, Linuxra, és kiírja, mekkora a megnyitott fájl.

1. **Beállítások → Bővítmények → Mappa megnyitása.** Készíts ott egy `file-size` nevű mappát.
2. Tegyél bele egy `plugin.toml` fájlt:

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

3. Mellé pedig a `file-size` nevű programot, amelynek futtathatónak kell lennie (`chmod +x file-size`):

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

4. **Keresés újra**, kapcsold be, nyiss meg egy videót, majd **Fájl → Bővítmények → How large is it?**

![Az új bővítmény válaszolt](../pictures/plugin-hu.webp)

Az összes üzenet és a bővítmények másik fajtája (egy könyvtár, amely a programba töltődik be) a **[Bővítmény írása](../plugins.hu.md)** oldalon van. Kiindulásnak jók a [plugins/example-program](../../plugins/example-program) és a
[plugins/example-library](../../plugins/example-library) mappák; mindkettő egyetlen forrásfájl.

![A bővítmények oldala](../pictures/plugins-hu.webp)

## Skinek

A skin egy mappa vagy egy zip fájl, benne egy `skin.toml` és, ha akarod, néhány ikon: színek és képek, program nélkül. Ugyanaz a skin működik az ExoImageViewerben, az ExoImageBrowserben és az ExoMotionben is. Egy linuxos ikonkészlet ikonjai változtatás nélkül bemásolhatók.
Minden, ami kell hozzá: **[Skin készítése](../skins.hu.md)**.

## Szövegek és nyelvek

A forráskódban a szövegek angolok (`@tr("…")` az `ui/*.slint` fájlokban). A fordítások a `lang/NYELV/LC_MESSAGES/exomotion.po` fájlokban vannak, és a programba fordulnak bele.

Új nyelv:

1. Másold a `lang/de` mappát `lang/KÓD` néven (két betű), és fordítsd le a `msgstr` sorokat. A `{}` helyére a program ír be valamit; annak meg kell maradnia.
2. Az `en` szöveget a nyelved két betűjével fordítsd: ebből tudja a program, melyik feliratot vegye először.
3. Vedd fel a nyelv nevét az `ui/settings.slint` listájába, a betűjelét pedig az `src/settings.rs` fájlban a `LANGUAGES` közé. Ha útmutató is van a nyelveden, azt az `src/app/about.rs` fájlban a `show_guide` nyitja meg.
4. A másképp írt billentyűnevek (Ctrl, Strg) az `src/keys.rs` `shown` függvényében vannak.
5. Fordítsd le a programot, és nézd végig a beállításokat és a menüket: a hosszú szavaknak ki kell férniük.

A szövegekben a magyar tegez, a német magáz („Sie”). Ennek az útmutatónak és a fejlesztői oldalaknak minden nyelven ugyanazok a fejezetei.

## A program módosítása

- Írd le megjegyzésben, miért, ha a kódból magából nem derül ki; a megjegyzések angolok.
- Soha semmi nem írja felül a felhasználó egyik fájlját sem. Az új fájlok saját nevet kapnak, és ami nem készült el teljesen, az törlődik.
- Semmi nem megy az internetre, hacsak a felhasználó nem kérte.
- A régebbi beállításfájlt az újabb programnak is olvasnia kell, és fordítva: az új mezőknek van alapértékük.
- A `cargo fmt`, a clippy és a tesztek hibátlanul fussanak le; a GitHub minden feltöltésnél mindet kipróbálja.

## Kiadások

1. Az új verzió a `Cargo.toml` fájlba, az újdonságok a `packaging/notes.md` fájlba.
2. Töltsd fel a `main` ágat, és várd meg, amíg az építés zöld.
3. Töltsd fel a `vVERZIÓ` címkét. A GitHub ekkor Debian 13-on elkészíti a csomagokat és az AppImage-et, kipróbálja őket, és elkészíti a kiadást az ellenőrzőösszegekkel.

## Hibák és javaslatok

A [hibajegyek oldalán](https://github.com/JoeSz/ExoMotion/issues). Ezek segítenek:

- a verzió (**Súgó → Az ExoMotion névjegye**) és a rendszer, Linuxon az is, hogy X11 vagy Wayland, és melyik csomag
- mit csináltál, mi történt, és mit vártál
- széteső képnél: mit ír a **Beállítások → Videó** oldal a „Most” után, és ugyanilyen-e a processzorral is
- összeomlás után a beállítások melletti `crash.txt` fájl (Linuxon `~/.config/exomotion`, Windowson `%APPDATA%\exomotion`)

Kérjük, ne csatolj olyan filmet, ami másé.
