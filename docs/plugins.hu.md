# Bővítmény írása

Nyelvek: [English](plugins.md) · Magyar · [Deutsch](plugins.de.md)

Egy bővítmény új menüpontokat tesz a **Fájl → Bővítmények** menübe. Egy mappa, benne egy `plugin.toml` fájllal és egy programmal vagy könyvtárral, ugyanúgy, mint az ExoImageViewerben.
Az ExoMotion ezeket a mappákat a beállításfájlja melletti `plugins` mappában (**Beállítások → Bővítmények → Mappa megnyitása**)
és a program melletti `plugins` mappában keresi. Minden bővítmény ki van kapcsolva, amíg a felhasználó be nem kapcsolja; csak a projekt sajátjai működnek kezdettől fogva.

| | `program` | `library` |
|---|---|---|
| Mi ez | önálló program | egy `.so`, `.dll` vagy `.dylib`, ami az ExoMotionbe töltődik be |
| Ha összeomlik | csak a művelet nem sikerül | az ExoMotion is leáll |
| Nyelvek | bármi | bármi, aminek van C-felülete |

A [plugins](../plugins) mappa két példája (`example-film-card`, `example-library`) a két fajtát mutatja be: a program egy kártyát mutat a filmről, és megnézi, végig olvasható-e a fájl, a könyvtár a nevet és a helyet írja ki. Mindegyik egyetlen forrásfájl. Az `example-film-card` a linuxos letöltésekben is benne van, kikapcsolva: **Beállítások → Bővítmények → Példa: filmkártya**. Ha magad szeretnéd lefordítani valamelyiket (az ExoMotion mappájában, Linuxon):

```bash
cd plugins/example-library                                # a könyvtár: csak a rustc kell hozzá
rustc --edition 2021 -O --crate-type cdylib -o example-library.so example-library.rs
cd ../.. && cargo build --release -p example-film-card      # a program: target/release/example-film-card
```

Az elkészült fájlt a példa `plugin.toml` fájljával együtt tedd egy saját mappába azon a mappán belül, amelyet a **Beállítások → Bővítmények → Mappa megnyitása** mutat, nyomd meg ott a **Keresés újra** gombot, és kapcsold be. Windowson a könyvtár neve
`example-library.dll`, a programé `example-film-card.exe`.

## plugin.toml

```toml
api = 2                     # könyvtárnál: 1
type = "program"            # vagy "library"
name = "Cover finder"
names = { de = "Coversuche", hu = "Borítókereső" }      # a név más nyelveken, ha van ilyen
about = "Finds the cover of the music."                 # egy mondat; abouts = { ... } ugyanúgy, mint fent
version = "0.1.0"
file = "cover-finder"       # a .exe, .so, .dll vagy .dylib végződést a rendszer szerint kapja
systems = ["linux"]         # csak ha nem működik mindenhol: "windows", "linux", "macos"

[[action]]
id = "find"
label = "Find the cover"    # a menüben látható szöveg; labels = { ... } más nyelvekhez
input = "file"              # ami most nyitva van; vagy "none"
```

## Program

Üzeneteket olvas a szabványos bemenetéről, és üzeneteket ír a szabványos kimenetére, ugyanolyan formában, mint az ExoImageViewer bővítményei. Egy üzenet
egy sor, benne egy JSON-objektum, mindig UTF-8-ban (Windowson is, ahol néhány nyelv magától mást választ). A fajtája a `type`
mezőben van. A kimenetet azonnal küldd el (flush).

Ami nem üzenet, az ismeretlen `type` és az ismeretlen mezők kimaradnak, mindkét félnél: így egy későbbi változat többet mondhat. A
szabványos kimenet csak az üzeneteké; minden másnak a szabványos hibakimenet a helye.

| Az ExoMotiontől | |
|---|---|
| `{"type":"run","action":"find","path":"/a/b.mkv","position":12.5}` | csináld ezt; a pozíció másodpercben van, a `path` üres, ha semmi nincs nyitva |
| `{"type":"cancel"}` | állj le, az eredmény már nem kell; két másodperc múlva az ExoMotion leállítja a programot |

| A programtól | |
|---|---|
| `{"type":"progress","value":0.5}` | 0 és 1 között |
| `{"type":"text","text":"..."}` | eredmény, ami egy ablakban jelenik meg |
| `{"type":"file","path":"/a/c.png"}` | eredmény, amit megnyit |
| `{"type":"done"}` | minden ki van írva |
| `{"type":"failed","reason":"..."}` | ezt a felhasználó látja |
| `{"type":"cancelled"}` | a `cancel` után |

Ha a bemenetnek vége, az ExoMotionnek már nincs szüksége a programra.

## Könyvtár

A két függvény és a szerkezetek az [exomotion_plugin.h](exomotion_plugin.h) fájlban vannak; az [example-library.rs](../plugins/example-library/example-library.rs) mindkettőt megmutatja.

## Felvevő

Az a program, amelynek `[recorder]` része van, a képernyőt veszi fel. Az ablak az ExoMotioné. Eddig egyetlen ilyen van, a [plugins/recorder](../plugins/recorder); ez a rész
még megváltozhat.

Az összes üzenet a [talk_recorder.rs](../src/talk_recorder.rs) fájlban van, és mindkét fél ezzel fordul.

| Az ExoMotiontől: `type` | Mezők |
|---|---|
| `sources` | `without`: egy folyamat, amelynek az ablakait nem sorolja fel |
| `microphones` | |
| `cameras` | `ffmpeg` |
| `show-camera`, `hide-camera` | `ffmpeg`, `id`, `inside` (egy forrás): kis ablakban, annak a sarkában |
| `select-area` | a felhasználó kijelölheti a képernyő egy részét |
| `find-way` | `ffmpeg`, `source`: melyik mód működik itt a legjobban? |
| `start` | `ffmpeg`, `way`, `coder`, `source`, `sounds`, `pointer`, `clicks`, `fps`, `quality` (0-tól 2-ig), `mp4`, `path`, `keep` (ha nem 0: csak ennyit őriz meg az utolsó percekből) |
| `pause`, `go-on`, `stop` | a `stop` befejezi a fájlt, semmi nem vész el (`keep` esetén: ami nincs elmentve, az elveszett) |
| `save` | `path`: az utolsó percek ebbe a fájlba, a megőrzés pedig megy tovább |

| A programtól: `type` | Mezők |
|---|---|
| `sources` | `sources`: lista, mindegyik a nevével (`name`); elöl a képernyők |
| `microphones` | `microphones`: lista, `id` és `name` mezőkkel |
| `cameras` | `cameras`: lista, `id` és `name` mezőkkel |
| `no-camera` | `reason`: nem jeleníthető meg (vagy már nem) |
| `area` vagy `no-area` | `source` |
| `way` vagy `no-way` | `way`, `coder` |
| `progress` | `seconds`, `bytes`, `lost` (képek) |
| `paused`, `goes-on` | |
| `silent` | `text`: egy sáv hang nélkül, és hogy miért |
| `recorded` vagy `failed` | `path` vagy `reason`: a vége |
| `saved` vagy `not-saved` | `path` vagy `reason`, a `save` után |
| `ended` | a `stop` után, `keep` esetén |

Egy forrás így néz ki: `{"kind":"screen","handle":1,"x":0,"y":0,"width":1920,"height":1080}`, ugyanez `area` fajtával, `{"kind":"window","handle":1,"process":2}`, vagy
`{"kind":"camera","id":"..."}`.
Egy hang így: `{"name":"...","kind":"computer"}`, `{"name":"...","kind":"program","process":2}` vagy `{"name":"...","kind":"microphone","id":"..."}`.

Ha a bemenetnek felvétel közben lesz vége, a program befejezi a fájlt, és utána kilép.

## A vágó

Az a program, amelynek `[cutter]` része van, vág és átalakít. A sáv és az ablak az ExoMotioné. Eddig egyetlen ilyen van, a [plugins/cutter](../plugins/cutter); ez a rész
még megváltozhat. Az összes üzenet a [talk_cutter.rs](../src/talk_cutter.rs) fájlban van.

| Az ExoMotiontől: `type` | Mezők |
|---|---|
| `tools` | `ffmpeg`, `ffprobe`: mindig ez az első |
| `look` | `paths` (fájlok és mappák), `below` (a bennük lévő mappák is) |
| `keys` | `path`, `parts`: hol kezdődnének újratömörítés nélkül? |
| `cut` | `path`, `parts` (mindegyik `{"from":1.5,"to":3.0}`), `exact`, `together`, `word` (a névhez), `otherwise` (egy mappa, ha a fájl mellé nem lehet írni) |
| `convert` | `jobs` (mindegyikben `path`, és `parts`, ha nem az egész kell), `wishes`, `trial` (csak ennyi másodperc a közepéből), `otherwise` |
| `pause`, `go-on`, `skip`, `cancel` | megelőzik az éppen végzett munkát |

| A programtól: `type` | Mezők |
|---|---|
| `looked`, a végén `looked-all` | `path`, `about` |
| `keys` | `path`, `begins`: minden részhez egy |
| `progress` | `number` (hányadik fájl, 0-tól), `value`, `all` (mindkettő 0 és 1 között), `speed`, `left` (másodperc; ha negatív: még nem tudni), `bytes` (várhatóan mekkora lesz) |
| `paused`, `goes-on` | |
| `file` | `number`, `end` (`done`, `skipped`, `failed`), `path`, `reason`, `notes`, `before`, `after` (bájt) |
| `finished` | az utolsó `look`, `cut` vagy `convert` teljesen kész |

Ha a bemenetnek vége, azonnal leáll; a félkész fájlt törli.

## Más eszközök és a távvezérlés

A projekt két további különleges programja, a `plugin.toml` fájljukban `[cast]` és `[remote]` résszel. Az üzeneteik a
[talk_cast.rs](../src/talk_cast.rs) és a [talk_remote.rs](../src/talk_remote.rs) fájlban vannak; ezek még megváltozhatnak.

- A [plugins/cast](../plugins/cast) megkeresi a Chromecastokat és a tévéket (DLNA) a saját hálózaton, odaadja nekik a lejátszott fájlt, és megmondja, hol
  tartanak. Csak ezt a fájlt adja ki, csak ennek az eszköznek, egy véletlenszerű címen; amit az eszköz nem ismer, azt az ffmpeg lejátszás közben átalakítja.
- A [plugins/remote](../plugins/remote) megmondja, mit nyomtak meg egy telefonon. Csak a saját hálózat eszközeinek válaszol, és általában csak kóddal. A bejáratok
  (`ways` a `start` üzenetben), mindegyik kikapcsolható:
  - `kodi` (8080-as port, `POST /jsonrpc`): a Kodi JSON-RPC-jének lejátszó része, HTTP-n, jelszóval. A könyvtár üres; a TCP 9090 nincs, mert az nem ismer jelszót.
  - `vlc` (8080-as port, `/requests/status.xml`, `playlist.xml`, `.json` formában is): a VLC webes felülete. A `browse` üres, az `in_play` nem csinál semmit: nem mutat és nem nyit meg fájlokat.
  - `mpd` (6600-as port): a Music Player Daemon szöveges protokollja, `password` és `idle` paranccsal. A sor az ExoMotion listája.
  - `mpc` (13579-es port): az MPC-HC webes felülete. Nem ismer jelszót, ezért ki van kapcsolva, amíg valaki nem kéri.
  - `page` (8010-es port, Windowson nincs): saját oldal a telefon böngészőjének, QR-kóddal.

  Ha egy port foglalt, a következő három egyikét használja; az `opened` megmondja, melyiket. A más helyről származó weboldalak kéréseit elutasítja.
