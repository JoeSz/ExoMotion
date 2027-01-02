# ExoMotion: a forráskód

Nyelvek: [English](code.en.md) · Magyar · [Deutsch](code.de.md)

Annak, aki először nyitja meg a forrásokat: mi hol van, mi történik az indítástól a képig, kié mi, és hol érdemes elkezdeni egy módosítást. Rövid áttekintés a [Fejlesztőknek](hu.md) oldalon van, a lefordítás menete a
[Lefordítás](building.hu.md) oldalon.

- [A mappák](#a-mappák)
- [Az indítástól a képig](#az-indítástól-a-képig)
- [Egy kattintás, és ami lesz belőle](#egy-kattintás-és-ami-lesz-belőle)
- [A fő típusok](#a-fő-típusok)
- [A szálak](#a-szálak)
- [A fájlok egyenként](#a-fájlok-egyenként)
- [Hol kezdjem?](#hol-kezdjem)

Három dolog, amit előbb jó tudni:

- **A program egy könyvtár.** A `src/main.rs` csak az a fájl, amelyre rákattintanak; a program a `src/lib.rs`. Linuxon a kis fájl futás közben tölti be a könyvtárat, így akkor is van, aki szól, ha hiányzik a Qt.
- **Az mpv játszik le, és saját állapota van.** A program parancsot ad, aztán figyel. Az ablak azt mutatja, amit az mpv mondott, nem azt, amit kértek tőle. (Kivétel a hangerő és a némítás: ezekkel azonnal tovább számol, mert a görgő gyorsabb, mint az
  mpv.)
- **Minden fájl első sorai elmondják, mire való.** Ha ez az oldal és egy fájl mást mond, a fájlnak van igaza.

## A mappák

| Mappa | Mi van benne |
|---|---|
| `src/` | maga a munka, témánként egy fájl. Az `app.rs`-en kívül itt szinte semmi nem tud az ablakról |
| `src/app/` | ami összeköti az ablakot és a munkát: ablakonként vagy témánként egy fájl |
| `src/picture/` | hogyan kerül az mpv képe az ablakba: egy megoldás Linuxra, egy a többire |
| `src/starter/` | az üzenetablak arra az esetre, ha hiányzik a Qt vagy más könyvtár (Linux) |
| `src/media_keys/` | a médiabillentyűk: egy fájl Linuxra, egy Windowsra |
| `ui/` | az ablakok, a [Slint](https://docs.slint.dev) nyelvén; az ikonok az `ui/icons/` mappában vannak |
| `plugins/` | a programmal járó bővítmények, mindegyik önálló program, és két példa |
| `lang/` | a fordítások; beleépülnek a programba |
| `docs/` | a használati útmutató, a fejlesztői oldalak, és hogyan készül bővítmény és skin |
| `packaging/` | ami az archívumokat és az AppImage-et készíti, és a következő kiadás szövege (`notes.md`) |
| `.github/workflows/` | mit csinál a GitHub minden feltöltéskor |
| `../exocommon` | önálló tároló emellett: az összes Exo program beállítóablaka, menüi, vezérlői és skinjei |

A `build.rs` a `.slint` fájlokból Rust kódot készít, beleteszi a fordításokat, és Linuxon lefordítja azt a kevés C++ kódot, amely a Qt-hez kell.

## Az indítástól a képig

1. Elindul a **`src/main.rs`**. Linuxon a `src/starter.rs` betölti az `exomotion.app` fájlt (a könyvtárat), és meghívja az `exomotion_main` függvényt. Ha ez nem megy, megmondja, mi hiányzik, és felajánlja a telepítését.
2. A **`main` a `src/lib.rs`-ben** beolvassa a beállításokat. Ha már fut egy ExoMotion, a `src/one_instance.rs` átadja annak a fájlokat, és ez a példány kilép.
3. A **`run` a `src/app.rs`-ben** elkészíti az ablakot (`MainWindow`, az `ui/main.slint` alapján), és elindítja az mpv-t: `Player::start` a `src/player.rs`-ben. A libmpv-t ekkor tölti be a `src/mpv.rs`. Libmpv nélkül is megnyílik az ablak, és szól.
4. A **`picture::attach`** összeköti az mpv-t és az ablakot. Linuxon (`src/picture/qt.rs`) egy `QOpenGLWidget` van a vezérlők alatt, abba rajzol az mpv. Máshol (`src/picture/gl.rs`) az mpv a Slint ablakába rajzol, közvetlenül azelőtt, hogy a Slint
   ráteszi a vezérlőit.
5. A `run` létrehozza az **`App`**-ot, innentől övé minden, és hozzáköti az ablak összes visszahívását. Megnyitja a parancssorban kapott fájlokat, és elindít egy időzítőt.
6. Az mpv megnyitja a fájlt, és kibontja a képet, ha lehet, a videókártyán. Ha kész egy kép, újrarajzolást kér, és a kép megjelenik.
7. Közben az „mpv events” szál a `State`-be írja, amit az mpv mond. Az időzítő **másodpercenként tízszer** meghívja az `App::refresh` függvényt: lemásolja az állapotot, és beállítja az ablak tulajdonságait.

A végén a `run` elmenti, amit meg kell őrizni: előbb azt, hol maradt félbe a videó, és a beállításokat, aztán a többit.

A 4. lépés kivétele a HDR HDR-monitoron: a saját ablakunk nem tudja megmutatni. Teljes képernyőn a kép ilyenkor az mpv ablakába költözik, és a sávot is az mpv rajzolja oda (`src/hdr.rs`, `src/app/hdr.rs`, `src/drawn_bar.rs`).

## Egy kattintás, és ami lesz belőle

„Fekete sávok levágása”, a menüből vagy a C billentyűvel:

```mermaid
flowchart LR
    menu["ui/main.slint<br>menü: root.act(Act.black-bars)"] --> act
    key["ui/main.slint<br>lenyomnak egy billentyűt"] --> keys["src/keys.rs<br>melyik parancs ez?"] --> act["src/app.rs<br>App::act(Act)"]
    act --> subject["src/app/watching.rs<br>mit jelent"] --> player["src/player.rs<br>parancs az mpv-nek"] --> mpv["src/mpv.rs<br>libmpv"]
    mpv -->|az mpv szála| state["State"] -->|másodpercenként tízszer| refresh["App::refresh<br>az ablak tulajdonságai"]
```

Minden parancs az `Act` egyik értéke, ez az `ui/bar.slint`-ben van. A menük, a gombok, a billentyűk és a távvezérlés mind ugyanabba a függvénybe futnak be: `App::act`. Így egy parancsot csak egyszer kell megírni.

## A fő típusok

| Típus | Fájl | Mi ez, és kié |
|---|---|---|
| `App` | `src/app.rs` | minden, ami a futó programhoz tartozik. Egy van belőle, az ablak szálán; a visszahívások `Rc<App>`-ként osztoznak rajta. A részei `Cell` és `RefCell` típusúak. A függvényei a `src/app/*.rs` fájlokban vannak szétosztva |
| `MainWindow` | `ui/main.slint` | az ablak. Az `App`-nak csak gyenge hivatkozása van rá, a `run` birtokolja |
| `Player` | `src/player.rs` | a parancsok az mpv-nek. `Arc<Player>`, mert az mpv szála is használja |
| `State` | `src/player.rs` | mit játszik: fájl, pozíció, hangerő, sávok … A `Player` zár mögött tartja, a `player.state()` másolatot ad |
| `Mpv` | `src/mpv.rs` | a kapcsolat a libmpv-vel, csak ez hívja a függvényeit. A `Player`-é |
| `Settings` | `src/settings.rs` | a `settings.toml`. Minden mezőnek van alapértéke, így a régebbi és az újabb fájlok is olvashatók |
| `Memory`, `Memo` | `src/memory.rs` | amit a videókról megjegyez: egyetlen SQLite fájl; a `Memo` egy videó benne |
| `Look` | `src/look.rs` | hogyan látszik a kép; az `options()` ebből csinálja az mpv beállításait. A `Memo`-ban van elmentve |
| `SubtitleLook` | `src/subtitles.rs` | ugyanez a feliratokhoz |
| `Playlist` | `src/playlist.rs` | a lista és a sorrendje. Sem az mpv-t, sem az ablakot nem ismeri |
| `Act`, `Command` | `ui/bar.slint`, `src/keys.rs` | mit lehet csinálni, és melyik billentyűvel |
| `Plugin`, `Worker` | `src/plugins.rs` | egy megtalált bővítmény, és egy, amelyik fut |

A `src/` nagy része úgy van megírva, hogy ablak és mpv nélkül is tesztelhető: a `Look` csak neveket és értékeket ad, a `Playlist` csak számokat. A tesztek az egyes fájlok végén vannak.

## A szálak

| Szál | Mit csinál |
|---|---|
| az ablaké | minden, ami a `src/app.rs`-ben és a `src/app/` mappában van. **Soha nem várhat**: se fájlra, se hálózatra, se az mpv-re |
| „mpv events” (`src/player.rs`) | várja az mpv híreit, és beírja őket a `State`-be |
| „subtitles” (`src/painter.rs`) | a dobozos feliratokat rajzolja. Megkérdezheti az mpv-t, milyen széles egy sor, és az mpv ráér válaszolni |
| „previews” (`src/preview.rs`) | egy második, kicsi mpv a csúszka fölötti képhez; csak akkor van, ha az egér járt ott |
| rövid időre | egy mappa fájljai, letöltések, egy videó felismerése, betűtípusok, más programok (`std::thread::spawn`, ahol kell) |

Ha egy szál elkészült, kétféleképpen adja át az eredményt: egy csatornán, amelybe az időzítő belenéz, vagy az `upgrade_in_event_loop` függvénnyel, amely az ablak szálán futtat le valamit. Az mpv-nek saját szálai is vannak; ide csak az
eseményeik érkeznek meg.

## A fájlok egyenként

### `src/`: a lejátszás

| Fájl | Mit csinál |
|---|---|
| `player.rs` | az állapot az ablaknak és a parancsok az mpv-nek. A legnagyobbak egyike; amit az mpv mond, a `State::take` függvénybe érkezik |
| `mpv.rs` | a libmpv: betöltés, parancsok, események, rajzolás. Az mpv minden `unsafe` hívása itt van |
| `load_mpv.rs` | Windows: gombnyomásra beszerzi a libmpv-t és az ffmpeget |
| `decoder.rs` | ki bontja ki a videót: a videókártya vagy a processzor |
| `look.rs` | méret, nagyítás, forgatás, színek, képarány |
| `improve.rs`, `improve.glsl` | a „Kép javítása”: egy program a videókártyának |
| `noise.rs` | zajszűrés, ugyanígy |
| `hdr.rs`, `drawn_bar.rs`, `shapes.rs` | valódi HDR az mpv ablakában: lehetséges-e, az oda rajzolt sáv, és az ikonjaink rajzként az mpv-nek |
| `sound.rs` | hangszín, csatornák, halk és hangos részek, Dolby Digital erősítőhöz |
| `tracks.rs` | sávok, fejezetek és hangeszközök, és a nevük a menükben |
| `subtitles.rs`, `painter.rs`, `fonts.rs` | a feliratok kinézete, amelyeket a program maga rajzol, a betűtípusok |
| `preview.rs` | a kis kép a csúszka fölött |
| `info.rs`, `media.rs` | a panel és az ablak a fájl adataival |
| `files.rs`, `playlist.rs` | fájlok, mappák, listák (m3u); sorrend, ismétlés, keverés |
| `memory.rs` | amit a videókról megjegyez |
| `web.rs`, `live.rs` | címek és a yt-dlp; élő adás mentése |

### `src/`: a program körülötte

| Fájl | Mit csinál |
|---|---|
| `lib.rs`, `main.rs`, `starter.rs` | az indítás, lásd fent |
| `settings.rs` | a beállítások, és hogy hol vannak a fájlok |
| `keys.rs`, `wheel.rs` | a billentyűk és az egér görgője |
| `toolbar.rs` | a gombok: melyek vannak, és melyek férnek el |
| `one_instance.rs` | a második indítás átadja a fájljait |
| `integrate.rs` | az asztal menüje és a „Megnyitás ezzel” |
| `media_keys.rs`, `hotkey.rs`, `hotkey_x11.rs`, `notify.rs` | médiabillentyűk, egy mindenhol működő billentyű, az asztal üzenetei |
| `setup.rs`, `update.rs`, `unzip.rs` | más programok beszerzése, és ennek az újabb változata |
| `plugins.rs` | a bővítmények megkeresése, indítása és leállítása |
| `talk.rs`, `talk_*.rs` | a program és a bővítményei közötti üzenetek. Mindkét oldal ezekkel a fájlokkal fordul |
| `small_http.rs` | egy kevés HTTP azoknak a bővítményeknek, amelyeket a saját hálózatról szólítanak meg |

### `src/app/`: az ablak és a munka

| Fájl | Mit köt össze |
|---|---|
| `../app.rs` | az indítás, az `act` az összes paranccsal, a `refresh` |
| `watching.rs` | a megnyitott videó: folytatás, kinézet, sávok, könyvjelzők, képkockák mentése |
| `list.rs` | a lejátszási lista, és mi jön egy fájl végén |
| `panels.rs` | a hang és a felirat panelje, és hogy hol van a felirat |
| `bar.rs`, `skins.rs`, `tray.rs` | a gombok, a skin, az ikon az óra mellett |
| `options.rs`, `storage.rs` | a beállítások: mit lehet állítani, oldalanként. Maga az ablak az exocommonban van |
| `media.rs`, `about.rs`, `setup.rs` | az adatok ablaka, a névjegy, és a kérdés telepítés előtt |
| `web.rs`, `subtitle_search.rs` | címek, videók mentése, az „Állapot” oldal; a feliratok weboldala |
| `system.rs` | médiabillentyűk, kívülről jövő parancsok, teendők mpv nélkül |
| `hdr.rs` | a kép az mpv ablakában: mikor megy oda, és mikor jön vissza |
| `plugins.rs` | mások bővítményei: a műveleteik és az oldalaik |
| `recorder.rs`, `cutter.rs`, `cast.rs`, `remote.rs` | a programmal járó négy bővítmény, mindegyikhez egy fájl |

### `ui/`: az ablakok

| Fájl | Mi látszik |
|---|---|
| `main.slint` | a főablak a menüivel. A Videó, a Hang és a Felirat menü kétszer van meg, a menüsorban és a jobb egérgombhoz; egy teszt hasonlítja össze őket |
| `controls.slint`, `bar.slint` | a szokásos elrendezés csúszkája és gombjai; az `Act` |
| `layouts.slint` | a másik hét elrendezés |
| `controls_look.slint`, `counter.slint` | mi van a képen lévő vezérlők mögött; az idő |
| `flat_slider.slint`, `jump_slider.slint`, `icon_button.slint`, `parts.slint` | kis részek |
| `picture.slint`, `panels.slint` | a kép, a hang, a felirat és a tévék panelje |
| `playlist.slint`, `start_page.slint`, `cutter.slint` | a lista, az oldal, amikor semmi nincs megnyitva, a vágás sávja |
| `recorder.slint`, `converter.slint`, `media.slint`, `plugins.slint`, `setup.slint`, `about.slint` | önálló ablakok |
| `settings.slint` | csak a beállítások szövegei |
| `theme.slint` | minden ablak színei és ikonjai |
| `words.slint` | szövegek, amelyek a Rust oldalnak kellenek |

### `plugins/`

Minden mappában van egy `plugin.toml`, a `main.rs` pedig olvassa a program üzeneteit, és válaszol rájuk.

| Mappa | Mit csinál | A nagyobb fájlok |
|---|---|---|
| `recorder/` | felveszi a képernyőt | `plan.rs` mit mond az ffmpegnek (csak szavak, jól tesztelve), `recording.rs` egy felvétel, `last_minutes.rs` az imént látottak megőrzése, `linux/` minden, ami ott más |
| `cutter/` | vág és átalakít | `cut.rs`, `convert.rs`, `probe.rs` mi van egy fájlban, `run.rs` az ffmpeg, és hogy hol tart |
| `cast/` | Chromecaston és tévén játszik le | `chromecast.rs`, `dlna.rs`, `search.rs` megkeresi őket, `serve.rs` kiadja a fájlt |
| `remote/` | a távvezérlés | appfajtánként egy fájl: `kodi.rs`, `vlc.rs`, `mpd.rs`, `mpc.rs`; `own_page.rs` a böngészős oldal |
| `example-film-card/`, `example-library/` | a bővítmények két fajtája, a lehető legrövidebben | egy-egy fájl |

## Hol kezdjem?

| Ezt szeretném | Itt nézd |
|---|---|
| új parancs | `Act` az `ui/bar.slint`-ben → `COMMANDS` a `src/keys.rs`-ben (név és billentyű; a lista fölött ott van a bejegyzések száma) → a neve a `command` függvényben az `ui/words.slint`-ben → mit csinál: `App::act` a `src/app.rs`-ben. Menübe: `ui/main.slint` |
| új csúszka a képhez | egy mező a `Look`-ban alapértékkel, és a beállítása az `options()`-ban (`src/look.rs`) → `LookValues` és a panel az `ui/picture.slint`-ben → `take_look` és `values` a `src/app/watching.rs`-ben |
| más is látszódjon, amit az mpv tud | a neve a `DETAILS` listában a `src/player.rs`-ben, utána `state.detail("név")` |
| új beállítás | egy mező a `Settings`-ben (`src/settings.rs`), utána egy sor a megfelelő oldalon a `src/app/options.rs`-ben |
| jegyezzen meg valamit videónként | `Memo` a `src/memory.rs`-ben. Az adatbázist a régebbi változatoknak is tudniuk kell olvasni, ezért az új dolgok saját táblát kapnak |
| egy szöveg módosítása | `@tr("…")` az `ui/` mappában, és ugyanaz az angol szöveg a `lang/*/LC_MESSAGES/exomotion.po` fájlokban |
| másként hívja a felvevő vagy a vágó az ffmpeget | `plugins/recorder/plan.rs`, `plugins/cutter/convert.rs`; a mellettük lévő tesztekben látszik az egész parancs |
| a távvezérlés ismerjen egy másik appot | új fájl a `plugins/remote/kodi.rs` mellé |
| a beállítóablak, a menük vagy a skinek módosítása | az [exocommonban](https://github.com/JoeSz/exocommon), egyszerre az összes Exo programhoz |
| valami a program módosítása nélkül | [egy bővítmény](../plugins.hu.md) |

Ha látni szeretnéd, mit kap az mpv, miközben kipróbálsz valamit: `EXOMOTION_MPV_LOG=/tmp/mpv.log`. Mielőtt beküldesz egy módosítást: [Tesztelés](hu.md#tesztelés) és [A program módosítása](hu.md#a-program-módosítása).
