# ExoMotion

[English](README.md)

![A főablak, fele világos, fele sötét](docs/pictures/main-hu.webp)

Videólejátszó Linuxra és Windowsra, amely képernyőt is felvesz, vág és átalakít. Szinte mindent lejátszik, mert a lejátszást az [mpv](https://mpv.io) végzi. Nem kell telepíteni:
kicsomagolod és elindítod.

- **Két mód.** Menüvel és sávokkal, vagy csak a videó, ahol az egér mozdulatára jönnek elő a gombok.
- **A te gombjaid, billentyűid, kinézeted.** Te választod ki a kép alatti gombokat és a sorrendjüket, minden billentyű átállítható, és 16 skin van hozzá.
- **Emlékszik.** Hol hagytad abba, melyik hangsávval és felirattal, milyen képbeállításokkal és könyvjelzőkkel, minden videónál, más néven is. Csak a saját gépeden.
- **Beszerzi, ami kell neki.** Ha hiányzik egy másik program (yt-dlp a videóoldalakhoz, ffmpeg a felvételhez), egyszer kérdez, és utána magától telepíti.
- **Szabad és nyílt forrású.** GPL-3.0, nincs reklám, nincs fiók, nincs adatgyűjtés. A hálózatot csak ahhoz használja, amit kérsz tőle.

**Használati útmutató:** [English](docs/guide/en.md) · [Magyar](docs/guide/hu.md)

| Saját gombsor | Képernyőfelvétel | Vágás újratömörítés nélkül |
|---|---|---|
| ![A gombok a beállításokban](docs/pictures/buttons-hu.webp) | ![A felvevő ablaka](docs/pictures/recorder-hu.webp) | ![Részek kijelölése egy filmben](docs/pictures/cut-hu.webp) |

**Még fiatal.** A lejátszó majdnem teljes. A Linuxos felvevő, a valódi HDR-kimenet és a tévén lejátszás új, és kevés gépen próbáltuk ki: kérjük,
[írd meg](https://github.com/JoeSz/ExoMotion/issues), ha valami nem működik.

## Mit tud?

**Lejátszás**

- Fájlok, mappák, lejátszási listák és címek: videóoldalak (yt-dlp-vel), élő adások, webrádió
- A mappa többi fájlja magától bekerül a listába; zenénél a borító látszik
- Sebesség, egy rész ismétlése, könyvjelzők, fejezetek, léptetés képkockánként
- Kis előnézeti képek a csúszka fölött
- Felirat fájlból vagy az internetről, egyszerre kettő is, hallás után időzítve, a neked tetsző kinézettel
- Videó mentése, vagy élő adásé, miközben megy

**Kép és hang**

- Fényerő, kontraszt, színek, élesség, zajszűrés, a fekete sávok levágása, nagyítás, forgatás, tükrözés, 3D-s filmek
- HDR filmek természetes színekkel normál monitoron, és valódi HDR-ben teljes képernyőn, HDR-monitoron
- Hangszínszabályzó, a halk és hangos részek kiegyenlítése, térhatás fejhallgatóhoz, zenék azonos hangerővel (ReplayGain)
- Dolby Digital és DTS változtatás nélkül az erősítőnek

**Képernyőfelvétel**

- A képernyő, egy része vagy egyetlen ablak, minden hanggal és a mikrofonnal, mindegyik külön sávon
- Az utolsó 1-30 perc, utólag elmentve
- Kamera a sarokban, kör a kattintás helyén, szünet, a végén MP4

**Vágás és átalakítás**

- Vágás újratömörítés nélkül, vagy pontosan, képkockára
- Egész mappák MKV-, MP4- vagy WebM-fájlba, x265-tel, x264-gyel, AV1-gyel vagy a videókártyával, vagy csak a hang
- A HDR megmarad, a HDR10+ és a Dolby Vision (8-as és 10-es fajta) is

**Más eszközökkel**

- Tévén és Chromecaston a hálózatodban
- Telefonról vezérelve: a Kodi, a VLC és az MPD alkalmazásaival, a KDE Connecttel, vagy Linuxon a telefon böngészőjéből

## Letöltés

A [kiadások](https://github.com/JoeSz/ExoMotion/releases) közül:

| Rendszer | Fájl |
|---|---|
| Windows 10 / 11 | `exomotion-…-windows-x86_64.zip`: csomagold ki, és indítsd el az `exomotion.exe` fájlt; az mpv-t felajánlja letöltésre |
| Linux, minden egy fájlban | `exomotion-…-linux-x86_64.AppImage`: tedd futtathatóvá, és indítsd el |
| Linux, kicsi | `exomotion-…-linux-x86_64.tar.gz`: a rendszer Qt 6-ja és `mpv` csomagja kell hozzá, és úgy néz ki, mint a többi Qt-programod |

A **Beállítások → Rendszer** oldalon beteheted a rendszer menüjébe és a „Megnyitás ezzel” listába, és ugyanott ki is veheted. macOS-en elvileg működik, de még senki nem próbálta.

Magyarul, németül és angolul.

## Fordítás

Rust 1.89 vagy újabb: `cargo build --release --workspace`

- Linux: a fordításhoz Qt 6 a fejlécfájljaival (qmake6) és C++-fordító, a futtatáshoz libmpv (`mpv` csomag).
- Windows: MinGW (windres) az ikonokhoz.
- A pluginok (`recorder`, `cutter`, `cast`, `remote`, `subtitles`) önálló programok: mindegyik a `plugin.toml` fájljával együtt az ExoMotion melletti `plugins/NÉV` mappába való.
- A csomagokat és az AppImage-et a `packaging/` szkriptjei készítik; minden lépés látható itt: `.github/workflows/build.yml`.
- A feliratkereséshez saját kulcs kell az [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) oldalról, az `opensubtitles.key` fájlba.

Írhatsz saját [plugint](docs/plugins.md) és [skint](docs/skins.md) is (a leírásuk angol).

## Licenc

GPL-3.0-or-later, lásd: [LICENSE](LICENSE). A skineknek saját licencük van, mindegyik a saját mappájában.
