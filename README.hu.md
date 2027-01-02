# ExoMotion

[English](README.md) · Magyar · [Deutsch](README.de.md)

![A főablak, fele világos, fele sötét](docs/pictures/main-hu.webp)

Videólejátszó Linuxra és Windowsra, amely képernyőt is felvesz, vág és átalakít. Szinte mindent lejátszik, mert a lejátszást az [mpv](https://mpv.io) végzi. Nem kell telepíteni:
kicsomagolod és elindítod.

### [📖 Használati útmutató](docs/guide/hu.md) · [🛠 Fejlesztőknek](docs/developer/hu.md) · [⬇ Letöltés](#letöltés)

- **A te gombjaid, billentyűid, kinézeted.** Nyolc elrendezés, 17 skin, és egy menüsor meg egy ikonsor, amit ki is kapcsolhatsz. Te választod ki a gombokat és a sorrendjüket. A billentyűk ugyanazok, mint a VLC-ben, és mindegyik átállítható.
- **Emlékszik.** Hol hagytad abba, melyik hangsávval és felirattal, milyen képbeállításokkal és könyvjelzőkkel, minden videónál, más néven is. Csak a saját gépeden.
- **Beszerzi, ami kell neki.** Ha hiányzik egy másik program (yt-dlp a videóoldalakhoz, ffmpeg a felvételhez), egyszer megkérdez, és utána magától beállítja.
- **Szabad és nyílt forrású.** GPL-3.0, nincs reklám, nincs fiók, nincs adatgyűjtés. A hálózatot csak ahhoz használja, amit kérsz tőle. Magyarul, németül és angolul.

## Így néz ki

| Még hét elrendezés, sávok nélkül is | Skinek saját színekkel és ikonokkal |
|---|---|
| ![A hét elrendezés](docs/pictures/layouts.webp) | ![Négy a skinekből](docs/pictures/skins.webp) |
| **Vágás újratömörítés nélkül** | **Egész mappák átalakítása** |
| ![Részek kijelölése egy filmben](docs/pictures/cut-hu.webp) | ![Az átalakítás ablaka](docs/pictures/convert-hu.webp) |
| **Képernyőfelvétel** | **Saját gombsor** |
| ![A felvevő ablaka](docs/pictures/recorder-hu.webp) | ![A gombok a beállításokban](docs/pictures/buttons-hu.webp) |
| **Színek, élesség, kevesebb zaj** | **Felirat a neked tetsző kinézettel** |
| ![A kép panelje](docs/pictures/picture-hu.webp) | ![A felirat panelje](docs/pictures/subtitles-hu.webp) |

## Mit tud?

A címek a [használati útmutató](docs/guide/hu.md) részletes leírásához visznek.

| | |
|---|---|
| **[Lejátszás](docs/guide/hu.md#első-lépések)** | Fájlok, mappák, lejátszási listák, zene a borítójával; sebesség, fejezetek, léptetés képkockánként, egy rész ismétlése, kis előnézeti képek az idősáv fölött |
| **[Folytatás](docs/guide/hu.md#hol-hagytam-abba)** | Megkérdezi, onnan folytassa-e, ahol abbahagytad; könyvjelzők; mindent videónként jegyez meg |
| **[Videóoldalak és élő adások](docs/guide/hu.md#videóoldalak-és-élő-adások)** | YouTube és sok más oldal (yt-dlp-vel), élő adások, webrádió; elment egy videót, vagy egy adást, miközben megy |
| **[Kép](docs/guide/hu.md#kép)** | Fényerő, kontraszt, színek, élesség, zajszűrés; nagyítás, forgatás, a fekete sávok levágása, másik képarány, a régi felvételek csíkozásának eltüntetése, 3D-s filmek; HDR |
| **[Hang](docs/guide/hu.md#hang)** | Hangszínszabályzó, a halk és hangos részek kiegyenlítése, térhatás fejhallgatóhoz, zenék azonos hangerővel, Dolby Digital és DTS változtatás nélkül az erősítőnek |
| **[Felirat](docs/guide/hu.md#felirat)** | Fájlból, egyszerre kettő is, hallás után igazítva; méret, szín és betűtípus |
| **[Felvétel](docs/guide/hu.md#képernyőfelvétel)** | Egy képernyő, egy része, egy ablak vagy a kamera, a gép hangja és a mikrofon külön sávon; az utolsó 1-30 perc, utólag elmentve |
| **[Vágás](docs/guide/hu.md#vágás) és [átalakítás](docs/guide/hu.md#átalakítás)** | Újratömörítés nélkül, vagy pontosan, képkockára; egész mappák x265-tel, x264-gyel, AV1-gyel vagy a videókártyával; a HDR10+ és a Dolby Vision (8-as és 10-es fajta) megmarad |
| **[Tévé](docs/guide/hu.md#lejátszás-a-tévén) és [telefon](docs/guide/hu.md#vezérlés-telefonról)** | Lejátszás Chromecaston vagy DLNA-s tévén; vezérlés a Kodi, a VLC és az MPD alkalmazásaival, a KDE Connecttel vagy a telefon böngészőjéből |
| **[Beállítások](docs/guide/hu.md#a-beállítások-oldalanként)** | Elrendezések, skinek, gombok, billentyűk, bővítmények |

**Még fiatal.** A lejátszó majdnem teljes. A linuxos felvevő, a valódi HDR és a tévén lejátszás új, és kevés gépen próbáltuk ki: kérjük,
[írd meg](https://github.com/JoeSz/ExoMotion/issues), ha valami nem működik.

## Letöltés

A [kiadások oldalán](https://github.com/JoeSz/ExoMotion/releases/latest):

| Rendszer | Fájl |
|---|---|
| Windows 10 / 11 | `exomotion-VERZIÓ-windows-x86_64.zip`: csomagold ki, és indítsd el az `exomotion.exe` fájlt; az mpv letöltését felajánlja |
| Linux, minden egy fájlban | `exomotion-VERZIÓ-linux-x86_64.AppImage`: tedd futtathatóvá, és indítsd el |
| Linux, kicsi | `exomotion-VERZIÓ-linux-x86_64.tar.gz`: a rendszered Qt 6-ja és `mpv` csomagja kell hozzá, és úgy néz ki, mint a többi Qt-programod |

- Mindkét linuxos fájlhoz glibc 2.39 vagy újabb kell (Debian 13, Fedora 42, Ubuntu 25.04, Arch …).
- A fájlok nincsenek aláírva, ezért a Windows az első indításkor figyelmeztethet.
- A **Beállítások → Rendszer** oldalon beteheted az asztal menüjébe és a „Megnyitás ezzel” listába, és ugyanott ki is veheted. A **Súgó → Az ExoMotion névjegye** ablakban újabb változatot kereshetsz, és a program a helyére is teszi.
- macOS-re nincs változat.

### Bővítmények

A felvétel, a vágás és átalakítás, a tévé és a távvezérlés egy-egy bővítmény. Minden letöltésben benne vannak, és egyenként kikapcsolhatók. További bővítmények abba a
mappába valók, amelyet a **Beállítások → Bővítmények → Mappa megnyitása** mutat; hogyan készül egy: [fejlesztőknek](docs/developer/hu.md#az-első-bővítmény).

## Fejlesztőknek

**[Fejlesztőknek](docs/developer/hu.md)**: [hogyan fordítható le](docs/developer/building.hu.md) Ubuntun, Fedorán, Archon és Windowsra, [milyen a forráskód](docs/developer/code.hu.md), hogyan tesztelhető. Amivel bővíthető: [bővítmények](docs/plugins.hu.md) bármilyen nyelven, [skinek](docs/skins.hu.md)
programozás nélkül, [fordítások](docs/developer/hu.md#szövegek-és-nyelvek).

Két másik programmal tartozik össze: [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) (képek nézegetése és módosítása) és [ExoImageBrowser](https://github.com/JoeSz/ExoImageBrowser)
(fotók rendezése és keresése). Mindegyik magában is működik.

## Licenc

GPL-3.0-or-later, lásd: [LICENSE](LICENSE). A színes ikonok a [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) ikonjai (GPL-3.0), vagy azok mintájára készültek. A skineknek
saját licencük van, mindegyik a saját mappájában.
