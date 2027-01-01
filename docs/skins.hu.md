# Skin készítése

Nyelvek: [English](skins.md) · Magyar · [Deutsch](skins.de.md)

A skin a program színeit és ikonjait változtatja meg. Egy mappa, benne egy `skin.toml` fájllal és, ha akarod, egy `icons` mappával. Nincs benne
program, csak színek és képek. Az ExoImageViewer, az ExoImageBrowser és az ExoMotion ugyanazt a formátumot olvassa, így egy skin mindháromban működik.

A program ezeket a mappákat a beállításfájlja melletti `skins` mappában (**Beállítások → Megjelenés → Mappa megnyitása**) és a program melletti `skins` mappában keresi. Ha
mindkettőben van ugyanolyan nevű mappa, a beállításfájl melletti számít. A skin a **Beállítások → Megjelenés** oldalon választható ki.

```
skins/
  midnight/
    skin.toml
    icons/
      document-open.svg
      media-playback-start.svg
```

### Vagy egyetlen zip fájl

A `skins/midnight.zip` ugyanúgy működik, mint a `skins/midnight` mappa: tedd a `skin.toml` fájlt és az `icons` mappát egy zipbe, és add tovább azt az egy fájlt. Senkinek nem
kell kicsomagolnia, a program így olvassa, és semmit nem ír a lemezre. A fájlok lehetnek a zip legfelső szintjén vagy mind egy mappában.
Ha van mellette ugyanolyan nevű mappa, az számít. Amíg tehát készítesz vagy módosítasz egy skint, dolgozz a mappában.
Egy zip legfeljebb 64 MB lehet, és nem lehet rajta jelszó.

## skin.toml

```toml
api = 1
name = "Midnight"
names = { hu = "Éjkék", de = "Nachtblau" }   # a név más nyelveken

[dark]                    # sötét rendszeren; [light] világoson
window = "#141a26"        # az ablakok háttere
text   = "#e6ebf5"
field  = "#0e131c"        # listák és szövegmezők
button = "#1f2838"        # gombok és kiemelkedő részek
accent = "#4c8dff"        # ami ki van választva, hivatkozások
border = "#2b3547"
canvas = "#0a0e15"        # a kép vagy a videó körül

[icons]
one-color = true          # a skin minden ikonja a szöveg színével rajzolódik
```

- **Az `api` és a `name` kivételével minden elhagyható.** A hiányzó szín vagy ikon olyan marad, mint skin nélkül.
- Ha van `[light]` és `[dark]` is, a program a „Világos vagy sötét” beállítását követi. Ha csak az egyik van, mindig azt használja.
- Ha egyik sincs, a skin csak az ikonokat cseréli.
- A színek így írandók: `#rrggbb`. Az `accent` színen lévő szöveg fekete vagy fehér, amelyik jobban olvasható.
- Teljes képernyőn a videó körül fekete marad, bármit mond is a `canvas`.
- Az ismeretlen kulcsot a program figyelmen kívül hagyja. A túl új `api` számú skint nem használja, és ezt a beállításokban kiírja.

Linuxon a gombok, a mezők és a menük is a skin színeit kapják. Windowson és macOS-en ezek a rendszer világos vagy sötét színeit tartják meg, minden más
a skinét kapja.

## Ikonok

Minden ikon külön SVG-fájl az `icons` mappában, legfeljebb 1 MB. **A fájl neve dönti el, melyik ikont cseréli le.** Ha egy fájl hiányzik vagy
hibás, nem baj: a program a saját ikonját veszi.

**Egy linuxos ikonkészlet (Papirus, Breeze, Adwaita …) ikonjai változtatás nélkül bemásolhatók**, a program ismeri a szokásos nevüket:

- Magukat a fájlokat másold, mappák nélkül. A készletekben minden mérethez külön mappa van; a 22-es vagy a 24-es a jó: `cp -L /usr/share/icons/Papirus/22x22/actions/*.svg icons/`,
  a mappák és a meghajtók a `places` és a `devices` mappában vannak. A `-L` a képeket másolja, nem a hivatkozásokat, amik közül sok csak az.
- Az a fájl, amit a program nem ismer, nem okoz gondot.
- Ha a készlet minden ikonja szürke, írd be: `one-color = true`, különben sötét ablakon alig látszanak.
- Egy név végződhet így is: `-symbolic`, mint a GNOME-ban. Ha mindkettő megvan, az enélküli számít.
- Ha továbbadod a skint, figyelj a készlet licencére.

Az ikonok 16 és 48 képpont közötti méretben látszanak, ezért 24-es vagy 32-es négyzetre rajzold őket, és hagyd el az apró részleteket.

Ha `one-color = true`, csak az ikonok alakja számít: a szöveg színével rajzolódnak, sötéten világossal, világoson sötéttel.

Az ExoMotion ikonjai:

| Fájl (`.svg` nélkül) | Hol | Ez is jó |
|---|---|---|
| `audio-volume-high` | hangerő | `audio-volume-medium`, `audio-volume` |
| `audio-volume-muted` | a hang ki van kapcsolva | |
| `audio-x-generic` | zene borító nélkül | `music` |
| `document-open` | megnyitás | |
| `document-save` | a lista mentése | |
| `list-add` | hozzáadás a listához | |
| `media-playback-pause` | szünet | |
| `media-playback-start` | lejátszás | |
| `media-playback-stop` | leállítás | |
| `media-playlist-repeat` | a lista ismétlése | `media-repeat-all` |
| `media-playlist-repeat-song` | egy fájl ismétlése | `media-playlist-repeat-one`, `media-repeat-single` |
| `media-playlist-shuffle` | véletlen sorrend | `media-shuffle` |
| `media-seek-backward` | néhány másodperccel vissza | |
| `media-seek-forward` | néhány másodperccel előre | |
| `media-skip-backward` | előző fájl | |
| `media-skip-forward` | következő fájl | |
| `only-picture` | csak a videó, sávok nélkül | `video-x-generic` |
| `pencil` | módosítás | `edit-rename` |
| `view-fullscreen` | teljes képernyő | |
| `view-restore` | kilépés a teljes képernyőből | |
| `view-media-playlist` | a lista megjelenítése | `view-list-details`, `view-list` |
| `view-refresh` | keresés újra | |
| `window-close` | bezárás, elvétel | `dialog-close` |
| `color-picker` | fényerő és színek | `color-select` |
| `draw-text` | felirat | `insert-text` |
| `edit-find` | felirat keresése | `magnifier` |
| `media-record` | képernyő felvétele | |
| `screenshot-all-monitors` | a kép mentése | `applets-screenshooter`, `camera-photo` |
| `settings` | beállítások | `settings-configure`, `configure`, `preferences-system` |
| `transform-crop` | vágás | `image-crop` |
| `show-menubar` | a menüsor | `application-menu`, `show-menu`, `open-menu` |
| `folder` | mappa megnyitása | `folder-video`, `folder-videos` |

A beállítások ablaka minden skinnél vonalas ikonokat mutat, a szöveg színében. Ha egy skin ott mást szeretne, ezeken a neveken hozhat sajátot: `page-general`, `page-look`, `page-toolbar`, `page-keys`, `page-playback`, `page-subtitles`, `page-storage`, `page-video`, `page-system`, `page-status`, `page-plugins`, `page-record`, `page-cut`, `page-cast`, `page-remote`, `page-other`.

A színeket a felhasználó is átírhatja a beállításokban. Ez a program beállításaiba kerül (`[own-colors."MAPPA".dark]`), a skin fájljaiba soha.

Amit egy skin nem hoz magával, az az ExoMotion saját ikonjai közül jön: a Papirus színes ikonjai, vagy `one-color = true` esetén, illetve az „Egyszerű” és a „Lebegő” elrendezésben egyszerű ikonok a szöveg színével. A program logója nem cserélhető.

## Kipróbálás

1. **Beállítások → Megjelenés → Mappa megnyitása**, és készíts ott egy mappát saját névvel. (A frissítés lecseréli a programmal jött skineket,
   ezért azoknak a másolatát módosítsd.)
2. A **Keresés újra** újra beolvassa a listát és a kiválasztott skint, akkor is, ha egy fájlt módosítottál.
3. Ha valami nem jó a `skin.toml` fájlban, az oka a lista alatt olvasható.
