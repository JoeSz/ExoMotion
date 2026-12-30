# ExoMotion: használati útmutató

Nyelvek: [English](en.md) · Magyar

![A főablak a listával](../pictures/main-hu.webp)

## Első lépések

Videót vagy zenét megnyithatsz dupla kattintással a fájlkezelőben, az ablakba húzva, a **Ctrl+O** billentyűkkel, vagy így indítva: `exomotion film.mkv`. A mappa többi fájlja magától bekerül a listába; ezt a
**Fájl** menüben kapcsolhatod ki. A videó a végén megáll, a zene megy tovább.

Két mód van: menüvel és sávokkal, vagy csak a videó (**Ctrl+H**). Ott és teljes képernyőn (**F**, vagy dupla kattintás) a gombok az egér mozdulatára jönnek elő.

A **Beállítások → Rendszer** oldalon az ExoMotion bekerül a rendszer menüjébe és a „Megnyitás ezzel” listába. Semmit nem telepít, és ugyanott ki is veheted.

## Billentyűk és egér

Mindegyik átállítható itt: **Beállítások → Billentyűk**.

| Billentyű | Mit csinál |
|---|---|
| **Szóköz** | lejátszás, szünet |
| **← →** | 10 másodperc; **Shift**: 3 másodperc, **Ctrl**: 1 perc, **Ctrl+Alt**: 5 perc |
| **↑ ↓**, görgő | hangerő, 200 %-ig |
| **M**, **S** | némítás, leállítás |
| **N**, **P** | következő, előző fájl |
| **R**, **L**, **Ctrl+L** | véletlen sorrend, ismétlés, a lista |
| **[ ] =** | lassabban, gyorsabban, normál sebesség |
| **E**, **Shift+E** | egy képkocka előre, vissza |
| **A**, **D** | egy rész ismétlése (eleje, vége, ki); könyvjelző |
| **B**, **J**, **K** | következő hangsáv; a hang korábban, később |
| **V**, **Shift+V**, **G**, **H** | következő felirat; elrejtés vagy megjelenítés; a felirat korábban, később |
| **Shift+H**, **Shift+J** | felirat időzítése hallás után |
| **Z**, **C** | a kép mérete: a következő; a fekete sávok levágása |
| **Ctrl** + görgő | nagyítás; húzással a kép mozog |
| **Ctrl+E**, **Ctrl+Shift+E**, **Ctrl+Alt+E** | kép; hang; a felirat kinézete |
| **F**, **F11**, **Ctrl+H** | teljes képernyő; csak a videó |
| **Shift+S** | a látott kép mentése |
| **Ctrl+T**, **Ctrl+I** | ugrás időpontra, fájladatok |
| **Ctrl+N**, **Ctrl+V** | cím megnyitása; a vágólapon lévő cím |
| **Ctrl+X**, **I**, **O** | vágás: a sáv, itt kezdődik egy rész, itt a vége |
| **Ctrl+K**, **Ctrl+D**, **Ctrl+Alt+R** | átalakítás, lejátszás másik eszközön, képernyőfelvétel |
| **Ctrl+P**, **Ctrl+B**, **Ctrl+Q** | beállítások; „jön a főnök” (megáll és elrejti); kilépés |

## Saját gombsor és kinézet

![A beállítások „Gombok” oldala](../pictures/buttons-hu.webp)

- **A sávok**: a menü, alatta az ikonsor, a kép alatt pedig a lejátszás gombjai. A **Nézet → Menüsor** és az **Ikonsor** elrejti vagy megmutatja őket; a menüt az **F10**, a **Ctrl+M** vagy a képen a jobb egérgomb hozza vissza.
- **Beállítások → Gombok**: itt kapcsolod ki és be az ikonsor és a lejátszás gombjait, és a sorokat húzással rendezheted. Ez minden elrendezésre és skinre érvényes. Ami egy keskeny ablakba nem fér be, az ott kimarad.
- **Beállítások → Megjelenés → Elrendezés**: hogyan áll az idősáv és a gombok. Az alapon kívül hét van: vonal, kapszulák, középpont, sziget, oldalsáv, egyszerű és lebegő (mint a GNOME Showtime). Bármelyik skin mehet
  bármelyik elrendezéssel.
- **Beállítások → Megjelenés**: világos, sötét, vagy ahogy a rendszer; 17 skin más színekkel és ikonokkal (skin nélkül az ikonok a Papirus ikonjai). A skinek mappájába továbbiakat is tehetsz ([így készül egy](../skins.md), angolul).
- **Beállítások → Rendszer**: az óra melletti ikon, és értesítés, ha új szám indul vagy elkészült valami.

## Hol hagytam abba?

A félbehagyott videónál megkérdezi, onnan folytassa-e (**Beállítások → Lejátszás**). A videót a tartalmáról ismeri fel, tehát más néven és más mappában is. A hangsávot, a feliratot, a képbeállításokat és a
könyvjelzőket is megjegyzi. Mindez a saját gépeden marad. Ha nem szeretnéd: **Fájl → Most ne jegyezzen meg semmit**, illetve **Ennek a videónak az elfelejtése**.

## Videóoldalak és élő adások

**Fájl → Cím megnyitása** (Ctrl+N), **Ctrl+V**, vagy húzz egy linket az ablakra. A videóoldalakhoz a yt-dlp program kell, a YouTube-hoz a Deno is. Ha hiányoznak, az ExoMotion egyszer megkérdez, letölti őket a saját
projektjük oldaláról, ellenőrzi, és megnyitja a videót. A **Beállítások → Állapot** oldalon látod, mi van meg, és ott frissíthetsz is: az oldalak gyakran változnak, a régi verzió egy idő után nem működik.

- **Videó** menü: a minőség, és a videó mentése a videóid közé, az „ExoMotion” mappába.
- **Az adás mentése mostantól**: az élő adást úgy írja ki, ahogy érkezik, teljes méretben, akkor is, ha közben megállítod.
- A másolásvédett oldalakat (Netflix és társai) nem támogatja.

## Kép

**Videó → Fényerő és színek** (Ctrl+E). Csak erre a videóra érvényes, hacsak nem teszed alapértelmezetté.

- A **Zajszűrés** régi vagy sötét felvételeknél segít.
- A **HDR** filmek normál monitoron maguktól természetes színűek. Teljes képernyőn, olyan monitoron, ahol be van kapcsolva a HDR, valódi HDR-ben mennek ki (Windowson, és Linuxon Wayland alatt).
  Ez új: a **Beállítások → Videó → Normál színekkel** kikapcsolja.
- Ha a kép lefagy vagy széteső, válaszd a processzort itt: **Beállítások → Videó → Mi csomagolja ki a videót**.

## Hang

- **Hang → Hangszín és csatornák** (Ctrl+Shift+E): minden videóhoz, vagy csak ehhez.
- A **Shift+L** közelebb hozza egymáshoz a halk és a hangos részeket: éjszaka jól jön.
- **Térhatás fejhallgatóhoz**: az 5.1-es és 7.1-es filmek hangja körülötted szól.
- **Beállítások → Lejátszás → Zenék azonos hangerővel**: azt használja, amit a fájlok a saját hangerejükről írnak (ReplayGain).
- Az optikai kábelen vagy HDMI-n lévő erősítő változtatás nélkül kapja a Dolby Digital és DTS hangot, ha ezt bekapcsolod itt: **Beállítások → Lejátszás**.

## Felirat

A videó melletti felirat magától elindul, mást az ablakra húzhatsz. Egy második felirat is látszhat felül.

- **Felirat → Felirat keresése az interneten**: először azt keresi, ami pontosan ehhez a fájlhoz készült, különben a cím alapján. A film mellé kerül. (Az OpenSubtitles.com oldalról, naponta öt.) Egy másik gomb egy
  másik oldalt nyit meg a böngésződben; ennek a címe a beállításokban átírható.
- Elcsúszott? Nyomd meg a **Shift+H**-t, amikor hallasz egy mondatot, és a **Shift+J**-t, amikor olvasod.

## Képernyőfelvétel

![A felvevő ablaka](../pictures/recorder-hu.webp)

**Fájl → Képernyő felvétele** (Ctrl+Alt+R): a képernyő, egy része, egy ablak, vagy csak a kamera. A **Ctrl+Shift+F9** bárhonnan elindítja és leállítja.

- Ha a gép hangját és a mikrofont is felveszed, az első sávon együtt vannak, és utána külön-külön is.
- **Utólag**: az ExoMotion megőrizheti az utolsó 1-30 percet, és egy gomb vagy a **Ctrl+Shift+F10** elmenti. Alapból ki van kapcsolva; amit nem mentesz el, azt törli.
- A fájlt másodpercenként írja: áramszünet után is lejátszható.
- **Linux, Wayland**: a rendszer kérdezi meg, mit szabad felvenni. A képernyő egy része, a kattintások köre, a kamera a sarokban és a bárhonnan működő billentyűk ott nincsenek.
- Egyetlen program hangját csak Windowson lehet felvenni.

## Vágás

![Részek kijelölése egy filmben](../pictures/cut-hu.webp)

**Fájl → Vágás** (Ctrl+X). Az **I** jelöli, hol kezdődik egy rész, az **O**, hol van a vége; annyi rész lehet, amennyit szeretnél. Az eredeti fájl soha nem változik.

Alapból semmit nem tömörít újra: ez gyors és veszteségmentes, de egy rész az előtte lévő kulcskockánál kezdődik. A **Pontosan, képkockára** csak a vágás körüli képeket tömöríti újra.

## Átalakítás

![Az átalakítás ablaka](../pictures/convert-hu.webp)

**Fájl → Videók átalakítása** (Ctrl+K): fájlok vagy egész mappák MKV-, MP4- vagy WebM-fájlba, vagy csak a hang. A kisebb CRF jobb képet és nagyobb fájlt jelent. A **Próba 10 másodpercen** megmutatja, milyen lesz a
kép, és mekkora lesz a fájl.

- A HDR megmarad, ha szeretnéd. Az x265 a HDR10+-t és a 8-as és 10-es fajta Dolby Visiont is megtartja, az AV1 a Dolby Visiont. A többi Dolby Vision kimarad, és ezt ki is írja.
- Az új fájl neve `NÉV_q24.done.mkv`. Ami már megvan, azt kihagyja, így egy mappát később is folytathatsz.

## Tévé és telefon

- **Lejátszás → Lejátszás másik eszközön** (Ctrl+D): Chromecast és DLNA-s tévék a hálózatodban.
- A **Távvezérlés** (Beállítások) alapból ki van kapcsolva. Bekapcsolva más lejátszók alkalmazásai vezérlik az ExoMotiont: Kodihoz a Kore vagy a Yatse, a VlcFreemote, a M.A.L.P. (Android), az Official Kodi Remote vagy
  a MaximumMPD (iPhone). Írd be az ott látható címet, portot és kódot. Linuxon a telefon böngészőjéhez is van egy oldal.
- A **KDE Connect** magától megtalálja az ExoMotiont.

## Kérdések és válaszok

### Hogyan kapok újabb változatot?

**Súgó → Az ExoMotion névjegye → Új változat keresése.** Csak ez a gomb kérdezi meg a GitHubot. Az új változatot letölti, ellenőrzi és kipróbálja, mielőtt a régi helyére teszi; ha bármi nem sikerül, a régi marad.

### Küld valamit az internetre?

Csak ahhoz, amit kérsz: egy cím megnyitásához, feliratkereséshez (a film ujjlenyomata és címe), egy hiányzó program letöltéséhez. Nincs fiók, és nem gyűjt adatot.

### Hol van minden?

A beállítások mappájában: Windowson `%APPDATA%\exomotion`, Linuxon `~/.config/exomotion` és `~/.local/share/exomotion`. A felvételek és a mentett videók a videóid között, az „ExoMotion” mappában vannak.

### A kis csomag vagy az AppImage?

Az AppImage-ben minden benne van, telepítés nélkül fut. A kicsi a rendszered Qt-ját és mpv-jét használja: úgy néz ki, mint a többi programod, és az mpv a rendszerrel együtt frissül.

### A Windows az első indításkor figyelmeztet

A program nincs digitálisan aláírva, mert az évente pénzbe kerül. A kiadás oldalán lévő ellenőrző összegekből látod, hogy a jó fájl van-e nálad.

### Lejátszik védett DVD-t vagy Blu-rayt?

Nem. A lemezeket nem támogatja.
