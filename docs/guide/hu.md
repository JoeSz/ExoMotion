# ExoMotion: használati útmutató

Nyelvek: [English](en.md) · Magyar · [Deutsch](de.md)

![A főablak a listával](../pictures/main-hu.webp)

Mit szeretnél csinálni?

| | |
|---|---|
| Kezdés | [Első lépések](#első-lépések) · [Az ablak](#az-ablak) · [Billentyűk és egér](#billentyűk-és-egér) · [A lista](#a-lista) · [Hol hagytam abba?](#hol-hagytam-abba) |
| Nézni és hallgatni | [Videóoldalak és élő adások](#videóoldalak-és-élő-adások) · [Kép](#kép) · [Hang](#hang) · [Felirat](#felirat) |
| Készíteni valamit | [Képernyőfelvétel](#képernyőfelvétel) · [Vágás](#vágás) · [Átalakítás](#átalakítás) |
| Más eszközök | [Lejátszás a tévén](#lejátszás-a-tévén) · [Vezérlés telefonról](#vezérlés-telefonról) |
| Magadra szabni | [Saját gombsor és kinézet](#saját-gombsor-és-kinézet) · [A beállítások, oldalanként](#a-beállítások-oldalanként) · [Parancssor](#parancssor) |
| Segítség | [Kérdések és válaszok](#kérdések-és-válaszok) |

## Első lépések

Videót vagy zenét megnyithatsz dupla kattintással a fájlkezelőben, az ablakba húzva, a **Ctrl+O** billentyűkkel, vagy így indítva: `exomotion film.mkv`. A **Fájl → Mappa megnyitása** (Ctrl+F) mindent megnyit, ami a mappában van,
a **Fájl → Legutóbbiak** alatt pedig azt találod, amit korábban nyitottál meg.

Amíg semmi nincs megnyitva, az ablakban egy mező vár: húzz rá egy videót, vagy kattints rá.

A mappa többi fájlja magától bekerül a listába; ezt a **Beállítások → Lejátszás** oldalon kapcsolhatod ki. A videó az utolsó képénél megáll, a zene a következő számmal megy tovább.

Két mód van: menüvel és sávokkal, vagy csak a videó (**Ctrl+H**). Ott és teljes képernyőn (**F** vagy dupla kattintás) a gombok az egér mozdulatára jönnek elő.

A **Beállítások → Rendszer** oldalon az ExoMotion bekerül az asztal menüjébe és a „Megnyitás ezzel” listába. Semmi nem települ, és ugyanott ki is veheted.

Azt játssza le, amit az [mpv](https://mpv.io) tud: MKV, MP4, WebM, AVI, MOV, TS, WMV és még sok más, zenénél pedig MP3, FLAC, Ogg, Opus, M4A, WAV és mások.

## Az ablak

Fentről lefelé: a menü, az ikonsor, a kép, és az idősáv a lejátszás gombjaival.

- **Az idősáv**: kattints rá, vagy húzd. Ha fölötte van az egér, egy kis kép mutatja, melyik jelenet van ott.
- **A lista** (Ctrl+L) a jobb oldalon nyílik meg.
- **A jobb egérgomb** a képen menüt nyit, benne a teljes **Videó** (méret, képarány, vágás képarányra, nagyítás …), **Hang** (sáv, kimenet …) és **Felirat** menüvel; a menüsort is ez hozza vissza. Amit itt állítasz, csak a lejátszásra érvényes, a fájl nem változik.
- A **Nézet → Fájladatok** (Ctrl+I) a méretet, a kodekeket, a bitrátát és a kihagyott képek számát mutatja.
- A **Nézet → Médiaadatok** (Ctrl+Shift+I) ablakában az látszik, ami a fájlba van írva (cím, előadó, év …), a **Kodekadatok** (Ctrl+J) ugyanebben az ablakban minden sávot mutat: kodek, képméret, bitráta, nyelv. Az értékek kijelölhetők és másolhatók.
- Ha a filmben tekersz, a kép jobb felső sarkában látod, hol tartasz, ha pedig a hangerőt állítod, akkor azt, a felirat betűtípusával, méretével és színével.
- A **T** egy pillanatra kiírja az időt, és azt, mennyi van hátra.
- **Teljes képernyőn** (és ha csak a videó látszik) a vezérlő a kép fölött van, és két másodperc után eltűnik. Két gomb csak itt van: az egyik teljes szélességben alulra teszi, vagy újra lebegteti; a másik egy kis panelt nyit a kinézetéhez:
  szín, fedettség és lekerekítés.

![A fájladatok panelje](../pictures/information-hu.webp)

A menüsort (**F10**) és az ikonsort a **Nézet** menüben kapcsolhatod be és ki. Hogyan választhatod ki a gombokat: [Saját gombsor és kinézet](#saját-gombsor-és-kinézet).

## Billentyűk és egér

Ugyanazok, mint a VLC-ben, ahol mindkét program tudja ugyanazt. Mindegyik átállítható itt: **Beállítások → Billentyűk**.

| Billentyű | |
|---|---|
| **Szóköz** | lejátszás, szünet |
| **← →** | 10 másodperc; **Shift**: 3 másodperc, **Ctrl**: 1 perc, **Ctrl+Alt**: 5 perc |
| **↑ ↓**, görgő | hangerő, 200 %-ig; a csúszkáján dupla kattintás: 100 % |
| **M**, **S** | némítás, leállítás |
| **N**, **P** | következő, előző fájl |
| **R**, **L**, **Ctrl+L** | véletlen sorrend, ismétlés, a lista |
| **[ ] =** | lassabban, gyorsabban, normál sebesség |
| **E**, **Shift+E** | egy képkocka előre, vissza |
| **Shift+N**, **Shift+P** | következő, előző fejezet |
| **X**, **Ctrl+B** | egy rész ismétlése (eleje, vége, ki); könyvjelző |
| **B**, **J**, **K** | következő hangsáv; a hang korábban, később |
| **V**, **Shift+V**, **G**, **H** | következő felirat; elrejtés vagy mutatás; a felirat korábban, később |
| **Shift+H**, **Shift+J** | a felirat igazítása hallás után |
| **W** | kép javítása: természetes, wow, sötét film, ki |
| **A**, **C**, **D** | a kép mérete: a következő; a fekete sávok levágása; a csíkozás eltüntetése: automatikus, mindig, ki |
| **Shift+A**, **Shift+C** | képarány: a következő; levágás arányra: a következő |
| **Ctrl** + görgő | nagyítás; húzással a kép mozog; **Ctrl+0**: nagyítás nélkül |
| **Alt+R**, **Ctrl+Shift+R** | forgatás jobbra, balra |
| **Ctrl+E**, **Ctrl+Shift+E**, **Ctrl+Alt+E** | kép; hang; a felirat kinézete |
| **Shift+L** | a halk és hangos részek kiegyenlítése |
| **F**, **F11**, **Ctrl+H**, **Esc** | teljes képernyő; csak a videó; vissza |
| **Shift+S**, **Shift+O** | a látott kép mentése; mentés és megnyitás az ExoImageViewerben |
| **T**, **Ctrl+T**, **Ctrl+I** | az idő kiírása, ugrás időpontra, fájladatok |
| **Ctrl+Shift+I**, **Ctrl+J** | médiaadatok, kodekadatok |
| **Ctrl+O**, **Ctrl+F** | fájlok, mappa megnyitása |
| **Ctrl+N**, **Ctrl+V**, **Shift+R** | cím megnyitása; a vágólapon lévő cím; a webes videó vagy adás mentése |
| **Ctrl+Y** | a lista mentése |
| **Ctrl+X**, **I**, **O** | vágás: a sáv, itt kezdődik egy rész, itt a vége |
| **Ctrl+R**, **Ctrl+D**, **Ctrl+Alt+R** | átalakítás, lejátszás másik eszközön, képernyőfelvétel |
| **Ctrl+P**, **Ctrl+Shift+B**, **Ctrl+Q** | beállítások; főnökgomb (megállít és elrejt); kilépés |
| **F1**, **Shift+F1**, **F10** | ez az útmutató, névjegy, a menüsor |

A billentyűzetek és fejhallgatók médiagombjai is működnek, akkor is, ha egy másik program van elöl.

## A lista

A **Ctrl+L** nyitja meg. Dupla kattintás elindít egy fájlt, húzással máshová teheted, a fölötte lévő mezővel kereshetsz benne. Amit a listára húzol, az hozzáadódik; amit a képre húzol, az lecseréli a listát.

- A **Véletlen sorrend** (R) és az **Ismétlés** (L: az egész lista, ez a fájl, ki) a **Lejátszás** menüben és a lista alatt van.
- A **Fájl → A lista mentése** (Ctrl+Y) egy `.m3u8` fájlt ír, amelyet más lejátszók is olvasnak. Az ilyen listát ugyanúgy nyithatod meg, mint bármelyik fájlt.
- Amit kivettél a listából, azt a megjelenő üzenet **Visszavonás** gombja visszahozza.
- Zenénél az ablak a borítót mutatja, ha van, a címmel és az előadóval.

## Hol hagytam abba?

![A kérdés, hogy folytassa-e](../pictures/question-hu.webp)

A félbehagyott videónál megkérdezi, onnan folytassa-e. A videót a tartalmáról ismeri fel, tehát más néven és más mappában is. A hangsávot, a feliratot, a képbeállításokat és a könyvjelzőket
is megjegyzi. Mindez a saját gépeden marad.

- A kérdésre csak az **Enter**, az **Esc** és a két gomb válaszol, a szóköz nem.
- Ha elölről indult, a képen egy gomb, a menüben pedig a **Lejátszás → Folytatás innen: …** visszavisz a régi helyre. Ezt addig nem felejti el, amíg túl nem jutottál rajta.
- A **Beállítások → Lejátszás** oldalon azt is kérheted, hogy kérdés nélkül folytassa, vagy hogy mindig elölről kezdje.
- Nem kérdez, ha a videó három percnél rövidebb, ha az első percben hagytad abba, vagy ha már majdnem vége volt.
- **Könyvjelzőt** (Ctrl+B) bárhová tehetsz, a listájuk itt van: **Lejátszás → Könyvjelzők**.
- Ha nem szeretnéd, arra való a **Fájl → Most ne jegyezzen meg semmit** és az **Ennek a videónak az elfelejtése**; a **Beállítások → Lejátszás → Minden videó elfelejtése** mindent elfelejt.

## Videóoldalak és élő adások

![A cím mezője](../pictures/address-hu.webp)

**Fájl → Cím megnyitása** (Ctrl+N), **Ctrl+V**, vagy húzz egy linket az ablakra. A cím lehet egy videó, egy élő adás, webrádió vagy egy videóoldal egyik lapja.

A videóoldalakhoz a yt-dlp program kell, a YouTube-hoz a Deno is. Ha hiányoznak, az ExoMotion egyszer megkérdez, letölti őket a saját projektjük oldaláról, ellenőrzi, és megnyitja a videót.
A **Beállítások → Állapot** oldalon látod, mi van meg, és ott frissíthetsz is: az oldalak gyakran változnak, ezért a régi verziók egy idő után nem működnek.

- **Videó → Minőség a weboldalakon**: mekkora lehet legfeljebb a kép, vagy csak a hang.
- A **Videó → Ennek a webes videónak a mentése** a videóid közé, az „ExoMotion” mappába teszi.
- **Az adás mentése mostantól**: az élő adást úgy írja ki, ahogy érkezik, teljes méretben, akkor is, ha közben megállítod. Ugyanez a menüpont fejezi be.
- A másolásvédett oldalakat (Netflix és társai) nem támogatja.

## Kép

![A kép panelje](../pictures/picture-hu.webp)

A **Videó → Fényerő és színek** (Ctrl+E) nyitja meg a panelt. Csak erre a videóra érvényes, hacsak meg nem nyomod a **Legyen ez az alap** gombot; az **Alapra állít** mindent visszavon.

- A **Kép javítása** (W) minden képet megmér, és magától állítja be a fényt, a párát, a kontrasztot és a színeket: **Természetes**, **Wow** (mély és színes) vagy **Sötét film**. Az **Erősség** mondja meg, mennyire. Alapból ki van kapcsolva; a videókártya végzi, a fájl marad, ahogy van. HDR filmhez nem használható.
- **Fényerő**, **Kontraszt**, **Telítettség**, **Gamma**, **Árnyalat** és **Élesség**.
- A **Zajszűrés** régi vagy sötét felvételeknél segít. A videókártya végzi.
- A **Sávosodás elsimítása az egyenletes színekben** akkor segít, ha az égbolton lépcsők látszanak.
- A **Videó → Videósáv** alatt választod ki a képet, ha a fájlban több is van, például egy másik kameraállás. Erre a videóra megjegyzi.
- **Videó → Méret** (A): a teljes kép, az ablak kitöltése, az ablak szélességére vagy magasságára, vagy az eredeti méret. A **Videó → Nagyítás** és a **Ctrl** a görgővel nagyít, húzással a kép mozog.
- A **Videó → Képarány** (Shift+A) átméretezi a képet, ha a videó rosszul tudja a sajátját; a **Videó → Levágás arányra** (Shift+C) levágja, ami azon kívül esik, ha a C nem találja meg a sávokat. Csak nézés közben, erre a videóra megjegyezve; a fájl marad, ahogy van.
- A **Videó → Fekete sávok levágása** (C) megkeresi és levágja őket. Magától soha nem teszi.
- A **Videó → Forgatás** elforgatja vagy tükrözi az oldalára dőlt telefonos filmeket.
- A mozgó dolgok **csíkozása** (régi tévéfelvétel, videokamera, DVD) magától eltűnik, ha a videó jelzi, hogy ilyen. Ha mégis látod, nyomd meg a **D**-t: akkor mindig eltünteti.
- A **Videó → 3D piros-kék szemüveghez** olyan filmekhez való, amelyekben mindkét kép benne van, egymás mellett vagy egymás alatt.
- A **Shift+S** a látott képet a képeid közé, az „ExoMotion” mappába menti.

### HDR

A HDR filmek normál monitoron maguktól természetes színűek. Teljes képernyőn, olyan monitoron, ahol be van kapcsolva a HDR, valódi HDR-ben mennek ki (Windowson, és Linuxon Wayland alatt). Ez új:
a **Beállítások → Videó → Normál színekkel** kikapcsolja.

A Dolby Vision filmeket szokásos HDR-ként játssza le. Az 5-ös fajtában, amelyet néhány streamingszolgáltató használ, csak Dolby Vision van: ennek a színei egyelőre rosszak.

### Ha a kép lefagy vagy szétesik

Válaszd a processzort itt: **Beállítások → Videó → Mi csomagolja ki a videót**. Lassabb, de nem függ a videókártyától.

## Hang

![A hang panelje](../pictures/sound-hu.webp)

- A **Hang → Hangsáv** (B) és a **Kimenet** alatt választod ki a nyelvet és a hangszórót. A **Kimenet** minden eszközt egyszer sorol fel; ugyanezek egy másik hangrendszeren át a **Minden más kimenet** alatt vannak. A **Hangfájl hozzáadása** egy másik fájlt játszik le a videóval.
- **Hang → Hangszín és csatornák** (Ctrl+Shift+E): tíz sáv és kész beállítások. Minden videóra érvényesek, vagy, ha be van kapcsolva az **Ez a hangszín csak ennél a videónál**, csak erre. A **Csatornák** monóvá teszi, csak az egyik oldalt szólaltatja meg, vagy felcseréli
  a balt és a jobbat.
- **Halk és hangos részek kiegyenlítése** (Shift+L): a beszéd érthető, a robbanások pedig nem ébresztenek fel senkit.
- **Térhatás fejhallgatóhoz**: az 5.1-es és 7.1-es filmek hangja körülötted szól.
- **A hang később** és **A hang korábban** (K, J), ha a száj és a hang nem illik össze.
- **Beállítások → Lejátszás → Zenék azonos hangerővel**: azt használja, amit a fájlok a saját hangerejükről írnak (ReplayGain).

### Erősítő optikai kábelen vagy HDMI-n

A **Beállítások → Lejátszás → Dolby Digital és DTS átadása változatlanul** úgy adja oda a hangot az erősítőnek, ahogy van. A **Más 5.1-es hang átalakítása Dolby Digitalra** ugyanezt teszi minden mással, mert egy optikai
kábelen egyébként csak két csatorna fér el. A hangerőt és a sebességet ilyenkor az erősítőn állítod. A kimenetét a **Hang** menüben választod ki.

## Felirat

![A felirat kinézetének panelje](../pictures/subtitles-hu.webp)

A videó melletti felirat (`film.srt`, `film.en.srt`) magától elindul; mást az ablakra húzhatsz. A rossz betűkkel írt régi fájlokat a legtöbb esetben jól olvassa.

- **Felirat**: melyik legyen, vagy egyik sem; a **V** a következőre vált, a **Shift+V** elrejti.
- A **Második felirat (felül)** egyszerre egy másik nyelvet is mutat: nyelvtanuláshoz jó.
- **A felirat kinézete** (Ctrl+Alt+E): betűtípus (a gép összes betűtípusa), félkövér, dőlt, méret, hely, sorköz, körvonal, tetszőleges szín; árnyék és doboz a szöveg mögött, mindkettő saját színnel és fedettséggel, a doboz lekerekítve is. A legfontosabbak a **Felirat** menüben is ott vannak, minden pedig a **Beállítások → Felirat** oldalon. A saját kinézetű (`.ass`) felirat megtartja a magáét.
  Ha éppen nincs felirat, két mintasor mutatja, milyen lesz. A színek listája melletti mezővel bármilyen más színt is kikeverhetsz.
- Ha a vezérlő a kép fölött van (teljes képernyő, csak a videó, a Sziget és a Lebegő elrendezés), a felirat fölé emelkedik, és vele együtt megy vissza a helyére.
- A **G** és a **H** időben eltolja. Vagy hallás után: nyomd meg a **Shift+H**-t, amikor hallasz egy mondatot, és a **Shift+J**-t, amikor olvasod.

![A beállítások „Felirat” oldala](../pictures/subtitle-page-hu.webp)

A **Felirat → Felirat keresése az interneten** egy feliratos oldalt nyit meg a böngésződben a film nevével: a feliratok.eu-t, vagy amit a **Beállítások → Felirat** oldalon megadsz. Maga az ExoMotion senkitől nem kérdez semmit. A letöltött
fájlt húzd rá a videóra, vagy tedd a film mellé ugyanazzal a névvel.

## Képernyőfelvétel

![A felvevő ablaka](../pictures/recorder-hu.webp)

**Fájl → Képernyő felvétele** (Ctrl+Alt+R). A **Ctrl+Shift+F9** bárhonnan elindítja és leállítja.

| | |
|---|---|
| **Mit** | egy képernyő, egy része, amelyet az egérrel jelölsz ki, egy ablak, vagy csak a kamera |
| **Hang** | minden, ami szól, és a mikrofon. Az első sávon együtt vannak, utána külön-külön is, hogy később is változtathass rajtuk. Egyetlen program hangját Windowson lehet felvenni. |
| **Minőség** | kis fájl, jó vagy nagyon jó; másodpercenként 30 vagy 60 kép |
| **Kamera** | a sarokban; egérrel húzhatod, görgővel méretezheted |
| **Az egérmutatóval együtt**, **Kattintások mutatása** | egy kör mutatja, hová kattintasz |
| **Indulás** | azonnal, vagy néhány másodperc múlva |
| **A végén MP4 legyen** | olyan programokhoz, amelyek nem ismerik az MKV-t |

- A videót a videókártya tömöríti, ha tudja, különben a processzor.
- A fájlt másodpercenként írja: áramszünet után is lejátszható.
- A felvételek a videóid között, az „ExoMotion” mappában vannak; a **Mappa** gomb megnyitja.

**Utólag**: az ExoMotion megőrizheti az utolsó 1-30 percet, és egy gomb vagy a **Ctrl+Shift+F10** elmenti. Ki van kapcsolva, amíg be nem kapcsolod; amit nem mentesz el, azt törli.

**Linux Waylanddel**: a rendszer kérdezi meg, mit szabad felvenni. A képernyő egy része, a kattintások köre, a kamera a sarokban és a bárhonnan működő billentyűk ott nincsenek.

A felvételhez ffmpeg kell. Ha hiányzik, az ExoMotion egyszer megkérdez, és beállítja.

## Vágás

![Részek kijelölése egy filmben](../pictures/cut-hu.webp)

A **Fájl → Vágás** (Ctrl+X) egy sávot nyit a kép alatt. Az **I** jelöli, hol kezdődik egy rész, az **O**, hol van a vége; annyi rész lehet, amennyit szeretnél. Mindegyiket lejátszhatod, és ki is törölheted. Az eredeti fájl soha nem változik.

- Alapból semmit nem tömörít újra: ez gyors és veszteségmentes, de egy rész az előtte lévő kulcskockánál kezdődik. A sáv kiírja, hol van az.
- A **Pontosan, képkockára** csak a vágások körüli képeket tömöríti újra.
- A **Minden részlet egy fájlba** összefűzi őket, különben minden részből külön fájl lesz.
- Az **Átalakítás** átadja a részeket az átalakítás ablakának.

A hangsávok, a feliratok és a fejezetek is átkerülnek. Az új fájl a régi mellé kerül, a neve `NÉV (vágott).mkv`.

## Átalakítás

![Az átalakítás ablaka](../pictures/convert-hu.webp)

**Fájl → Videók átalakítása** (Ctrl+R): húzz oda fájlokat vagy egész mappákat, válassz, és nyomd meg az **Átalakítás** gombot.

- **Mire**: MKV, MP4 vagy WebM, vagy csak a hang MP3, M4A vagy FLAC fájlba.
- **A kép tömörítése**: H.265 (kicsi és szép), H.264 (mindenhol megy), AV1 (a legkisebb, lassú), a videókártya (gyors, nagyobb), vagy sehogy.
- **CRF**: a kisebb szebb, de nagyobb fájl; 20 és 28 között szokás. A **Részletek megtartása** kevésbé simít.
- **Méret**, **Fekete sávok keresése és levágása**, és az, hogy mi legyen a hanggal.
- A **Próba 10 másodpercen** megmutatja, milyen lesz a kép, és mekkora lesz a fájl, mielőtt órákat várnál.

A HDR megmarad, ha szeretnéd, vagy normál színekké alakul. Az x265 a HDR10+-t és a 8-as és 10-es fajta Dolby Visiont is megtartja, az AV1 csak az ilyen Dolby Visiont. A többi Dolby Vision kimarad, és ezt ki is írja.

Az új fájl neve `NÉV_q24.done.mkv`. Ami már megvan, azt kihagyja, így egy mappát később is folytathatsz. Szüneteltetheted, egy fájlt kihagyhatsz, vagy leállíthatod.

## Lejátszás a tévén

![Tévé kiválasztása](../pictures/cast-hu.webp)

A **Lejátszás → Lejátszás másik eszközön** (Ctrl+D) megkeresi a hálózatodon lévő Chromecastokat és DLNA-s tévéket. Kattints az egyikre, és a videó ott megy tovább. Az ExoMotion gombjai és billentyűi ilyenkor a tévét vezérlik; az **Ezen a gépen**
visszahozza a videót.

Amit a tévé nem ismer, azt lejátszás közben átalakítja; ehhez ffmpeg kell. A felirat is átmegy. Csak ezt az egy fájlt adja ki, és csak ennek az eszköznek.

Ha nincs találat: az eszköz legyen bekapcsolva és ugyanazon a hálózaton, és lehet, hogy egy tűzfalon át kell engedned az ExoMotiont.

## Vezérlés telefonról

![A távvezérlés oldala](../pictures/remote-hu.webp)

A **Beállítások → Távvezérlés** ki van kapcsolva, amíg be nem kapcsolod ezt: **A hálózatomon lévő telefonok vezérelhetik az ExoMotiont**. Utána többféleképpen is lehet:

- **Appok a Kodihoz**: Kore vagy Yatse (Android), Official Kodi Remote vagy SYBU (iPhone).
- **Appok a VLC-hez**: VlcFreemote, Wifi Remote Play (Android).
- **Appok az MPD-hez**: M.A.L.P. (Android), MaximumMPD (iPhone).
- **Oldal a telefon böngészőjének** (Linuxon): olvasd be a képet a telefon kamerájával.
- A **KDE Connect** magától megtalálja az ExoMotiont, semmit nem kell bekapcsolni.

Írd be az appba az ott látható címet, portot és kódot. Csak a saját hálózatod eszközeinek válaszol. Az MPC-HC appjai nem ismernek jelszót, ezért alapból ki vannak kapcsolva.

## Saját gombsor és kinézet

![A beállítások „Megjelenés” oldala](../pictures/appearance-hu.webp)

**Beállítások → Megjelenés**

- **Világos vagy sötét**, vagy ahogy a rendszer.
- **Elrendezés**: hogyan áll az idősáv és a gombok. A szokásoson kívül hét van: Vonal, Kapszulák, Középpont, Sziget, Oldalsáv, Egyszerű és Lebegő; az utóbbinál a gombok szabadon vannak a képen.
- **Skin**: 17 van, más színekkel és ikonokkal. Bármelyik skin mehet bármelyik elrendezéssel. A skinek mappájába továbbiakat is tehetsz ([így készül egy](../skins.hu.md)).
- **Ikonok**: alapból a skin ikonjai; helyettük egy másik skiné vagy az ExoMotion sajátja is választható.
- **Színek**: a skin minden színét átírhatod, bármikor: kattints a mezőjére és válassz, vagy írd be. Maga a skin nem változik, a **Mind vissza** mindent visszaállít. Minden skinnek, és a világosnak meg a sötétnek is saját színei vannak.

![Egy skin egyik színének átírása](../pictures/colours-hu.webp)

![A hét elrendezés](../pictures/layouts.webp)

![Csak a videó, a „Lebegő” elrendezéssel](../pictures/floating-hu.webp)

**Beállítások → Gombok**

![A beállítások „Gombok” oldala](../pictures/buttons-hu.webp)

- Először azt válaszd ki, melyikről van szó: a lejátszás gombjairól vagy az ikonsorról.
- Kapcsold be és ki a gombokat, a sorokat pedig húzással rakd sorba. A **Vonal hozzáadása** vonalat tesz két csoport közé.
- Ez minden elrendezésre és minden skinre érvényes. Ami egy keskeny ablakba nem fér be, az ott kimarad.
- Alatta állíthatod be, milyen legyen a vezérlő a kép fölött: szín, fedettség, lekerekítés, és hogy teljes szélességű-e.

## A beállítások, oldalanként

A bal felső mező beállítást, parancsot vagy bővítményt keres. Minden azonnal érvényes, semmit nem kell jóváhagyni; az **Esc** bezárja az ablakot.

| Oldal | Mi van ott |
|---|---|
| **Általános** | csak egy példány; ikon az óra mellett, a kinézete, és hogy bezárt ablaknál ott maradjon-e a program; értesítések; a betűk mérete |
| **Megjelenés** | világos vagy sötét, nyelv, a program ikonja, elrendezés, skin és a színei: [fent](#saját-gombsor-és-kinézet) |
| **Gombok** | a gombok és a sorrendjük, menüsor, ikonsor, a kép fölötti vezérlő kinézete: [fent](#saját-gombsor-és-kinézet) |
| **Lejátszás** | a mappa többi fájlja, folytatás, zenék azonos hangerővel, erősítő |
| **Felirat** | melyik induljon magától, feliratos weboldal, és a kinézete: [fent](#felirat) |
| **Videó** | mi csomagolja ki, az ablak rajzolása a processzorral, HDR |
| **Rendszer** | az asztal menüje és a „Megnyitás ezzel” |
| **Tárolás** | melyik mappában legyenek a beállítások és az adatok: [lent](#hol-van-minden) |
| **Billentyűk** | minden parancs a billentyűivel: nyomd meg a **Módosítás** gombot, aztán az új billentyűt |
| **Állapot** | az ExoMotion által használt programok, hiányzik-e vagy elavult-e valamelyik, és egy gomb, ami telepíti őket |
| **Bővítmények** | mindegyik bővítményt be- és kikapcsolja; mappa a továbbiaknak |
| egy oldal minden bővítménynek | mit tud, és a saját beállításai |

![A „Lejátszás” oldal](../pictures/playback-hu.webp)

![A „Videó” oldal](../pictures/video-hu.webp)

![A „Rendszer” oldal](../pictures/system-hu.webp)

![A „Billentyűk” oldal](../pictures/keys-hu.webp)

![Az „Állapot” oldal](../pictures/status-hu.webp)

### Bővítmények

![A „Bővítmények” oldal](../pictures/plugins-hu.webp)

A felvevő, a vágás és átalakítás, a lejátszás másik eszközön és a távvezérlés ennek a projektnek a bővítményei. Kezdettől be vannak kapcsolva, és ki is kapcsolhatod őket. Mindegyik külön program: ha
összeomlik, a videó megy tovább.

A **Példa: filmkártya** (Linuxon) azoknak szól, akik bővítményt szeretnének írni. Ki van kapcsolva; bekapcsolva megmutatja a film nevét, mappáját, méretét és hogy hol tartasz benne, és végig tudja olvasni a fájlt, hogy kiderüljön, ép-e (**Fájl → Bővítmények**).

Mások bővítményei ki vannak kapcsolva, amíg be nem kapcsolod őket. Egy bővítmény mindent megtehet, amit te ezen a gépen: csak olyat használj, amiben megbízol. Hogyan készül egy: [fejlesztőknek](../developer/hu.md#az-első-bővítmény).

## Parancssor

```
exomotion                              megnyitja az ablakot
exomotion film.mkv                     lejátszik egy fájlt
exomotion Series/ music.mp3 list.m3u8  több fájl, mappa és lista
exomotion https://example.org/video    egy cím
exomotion --version                    kiírja a verziót
```

Ha az ExoMotion már nyitva van, a fájlok abban az ablakban nyílnak meg. Ezt a **Beállítások → Általános → Egy ablak** kapcsolja ki.

## Kérdések és válaszok

### Hogyan kapok újabb változatot?

![A névjegy ablaka](../pictures/about-hu.webp)

**Súgó → Az ExoMotion névjegye → Új változat keresése.** Csak ez a gomb kérdezi meg a GitHubot. Az új változatot letölti, ellenőrzi és kipróbálja, mielőtt a régi helyére teszi; ha bármi nem sikerül, a régi marad.

### Küld valamit az internetre?

Csak ahhoz, amit kérsz: egy cím megnyitásához, egy hiányzó program letöltéséhez, új változat kereséséhez. Nincs fiók, és nem gyűjt adatot.

### Hol van minden?

![A beállítások „Tárolás” oldala](../pictures/storage-hu.webp)

| | Windows | Linux |
|---|---|---|
| A beállítások, a saját skinjeid és bővítményeid | `%APPDATA%\exo\motion` | `~/.config/exo/motion` |
| Amit a videókról megjegyez, a letöltött programok (yt-dlp, Deno, ffmpeg) | `%LOCALAPPDATA%\exo\motion` | `~/.local/share/exo/motion` |

Új telepítésnél a beállítások a program mellé, az `exo-data` mappába kerülnek; a táblázat helye akkor számít, ha ott már vannak, vagy ha a program mellé nem lehet írni. A **Beállítások → Tárolás** oldalon mindkettőnek más helyet választhatsz: a program mellett, így a mappája egészben magaddal vihető, a felhasználói mappában, vagy bárhol máshol. A váltás a következő indításkor történik.

Amit egy régebbi változat az `exomotion-data` vagy a `~/.config/exomotion` (`%APPDATA%\exomotion`) mappában hagyott, az első indításkor átkerül. A régi fájlok megmaradnak, amíg azon az oldalon le nem törlöd őket.

A felvételek és a mentett videók a videóid között, az „ExoMotion” mappában vannak.

### A kis csomag vagy az AppImage?

Az AppImage-ben minden benne van, és telepítés nélkül fut. A kicsi a rendszered Qt-ját és mpv-jét használja: úgy néz ki, mint a többi programod, és az mpv a rendszerrel együtt frissül.

### Linuxon egy ablak azt írja, hogy nem tud elindulni

Kiírja, mi hiányzik, és telepíteni is tudja. Ha azt írja, hogy a rendszer Qt-ja túl régi: Archon és rokonain segít a frissítés; Fedorán, Debianon és Ubuntun használd az AppImage-et, abban a saját Qt-ja is benne van.

### A Windows az első indításkor figyelmeztet

A program nincs digitálisan aláírva, mert az évente pénzbe kerül. A kiadás oldalán lévő ellenőrzőösszegekből látod, hogy a jó fájl van-e nálad.

### Lejátszik védett DVD-t vagy Blu-rayt?

Nem. A lemezeket nem támogatja.

### Valami nem működik

Kérjük, [írd meg](https://github.com/JoeSz/ExoMotion/issues): melyik változat (**Súgó → Az ExoMotion névjegye**), melyik rendszer, és mit csináltál.
