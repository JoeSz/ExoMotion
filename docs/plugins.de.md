# Eine Erweiterung schreiben

Sprachen: [English](plugins.md) · [Magyar](plugins.hu.md) · Deutsch

Eine Erweiterung fügt Einträge in **Datei → Erweiterungen** hinzu. Sie ist ein Ordner mit einer Datei `plugin.toml` und einem Programm oder einer Bibliothek, wie bei ExoImageViewer.
ExoMotion sucht solche Ordner in `plugins` neben seiner Einstellungsdatei (**Einstellungen → Erweiterungen → Ordner öffnen**)
und in `plugins` neben dem Programm. Jede Erweiterung ist aus, bis der Benutzer sie einschaltet; nur die dieses Projekts sind von Anfang an eingeschaltet.

| | `program` | `library` |
|---|---|---|
| Was es ist | ein eigenes Programm | eine `.so`, `.dll` oder `.dylib`, die in ExoMotion geladen wird |
| Bei einem Absturz | schlägt nur die Aktion fehl | endet auch ExoMotion |
| Sprachen | jede | jede mit einer C-Schnittstelle |

Die beiden Beispiele im Ordner [plugins](../plugins) (`example-film-card`, `example-library`) zeigen beide Arten: Das Programm zeigt eine Karte des Films und prüft, ob sich die Datei bis zum Ende lesen lässt, die Bibliothek nennt Name und Stelle. Jedes ist eine einzige Quelldatei. `example-film-card` ist auch in den Downloads für Linux enthalten, ausgeschaltet: **Einstellungen → Erweiterungen → Beispiel: Filmkarte**. Wenn Sie eines selbst bauen möchten (im Ordner von ExoMotion, unter Linux):

```bash
cd plugins/example-library                                # die Bibliothek: nur rustc ist nötig
rustc --edition 2021 -O --crate-type cdylib -o example-library.so example-library.rs
cd ../.. && cargo build --release -p example-film-card      # das Programm: target/release/example-film-card
```

Legen Sie die entstandene Datei zusammen mit der `plugin.toml` des Beispiels in einen eigenen Ordner innerhalb des Ordners, den **Einstellungen → Erweiterungen → Ordner öffnen** zeigt, drücken Sie dort **Erneut suchen**, und schalten Sie es ein. Unter Windows heißt die
Bibliothek `example-library.dll` und das Programm `example-film-card.exe`.

## plugin.toml

```toml
api = 2                     # bei einer Bibliothek: 1
type = "program"            # oder "library"
name = "Cover finder"
names = { de = "Coversuche", hu = "Borítókereső" }      # der Name in anderen Sprachen, falls es welche gibt
about = "Finds the cover of the music."                 # ein Satz; abouts = { ... } wie oben
version = "0.1.0"
file = "cover-finder"       # .exe, .so, .dll oder .dylib kommt je nach System hinzu
systems = ["linux"]         # nur, wenn es nicht überall läuft: "windows", "linux", "macos"

[[action]]
id = "find"
label = "Find the cover"    # der Text im Menü; labels = { ... } für andere Sprachen
input = "file"              # was gerade offen ist; oder "none"
```

## Ein Programm

Es liest Nachrichten von seiner Standardeingabe und schreibt Nachrichten in seine Standardausgabe, in derselben Form wie die Erweiterungen von ExoImageViewer. Eine Nachricht ist
eine Zeile mit einem JSON-Objekt, immer in UTF-8 (auch unter Windows, wo manche Sprachen von selbst etwas anderes wählen). Ihre Art steht im Feld
`type`. Schicken Sie die Ausgabe sofort ab (flush).

Was keine Nachricht ist, ein unbekannter `type` und unbekannte Felder werden übergangen, von beiden Seiten: So kann eine spätere Version mehr sagen. Die
Standardausgabe ist nur für Nachrichten da; alles andere gehört in die Standardfehlerausgabe.

| Von ExoMotion | |
|---|---|
| `{"type":"run","action":"find","path":"/a/b.mkv","position":12.5}` | tu das; die Position ist in Sekunden, `path` ist leer, wenn nichts offen ist |
| `{"type":"cancel"}` | hör auf, das Ergebnis wird nicht mehr gebraucht; nach zwei Sekunden wird das Programm beendet |

| Vom Programm | |
|---|---|
| `{"type":"progress","value":0.5}` | von 0 bis 1 |
| `{"type":"text","text":"..."}` | ein Ergebnis, das in einem Fenster gezeigt wird |
| `{"type":"file","path":"/a/c.png"}` | ein Ergebnis, das geöffnet wird |
| `{"type":"done"}` | alles ist gesagt |
| `{"type":"failed","reason":"..."}` | wird dem Benutzer gezeigt |
| `{"type":"cancelled"}` | nach `cancel` |

Endet die Eingabe, braucht ExoMotion das Programm nicht mehr.

## Eine Bibliothek

Die beiden Funktionen und die Strukturen stehen in [exomotion_plugin.h](exomotion_plugin.h); [example-library.rs](../plugins/example-library/example-library.rs) zeigt beide.

## Ein Aufnahmeprogramm

Ein Programm mit einem Teil `[recorder]` nimmt den Bildschirm auf. Das Fenster gehört zu ExoMotion. Bisher gibt es nur eines, [plugins/recorder](../plugins/recorder); dieser Teil kann
sich noch ändern.

Alle Nachrichten stehen in [talk_recorder.rs](../src/talk_recorder.rs), beide Seiten werden damit kompiliert.

| Von ExoMotion: `type` | Felder |
|---|---|
| `sources` | `without`: ein Prozess, dessen Fenster nicht genannt werden |
| `microphones` | |
| `cameras` | `ffmpeg` |
| `show-camera`, `hide-camera` | `ffmpeg`, `id`, `inside` (eine Quelle): in einem kleinen Fenster in ihrer Ecke |
| `select-area` | lässt den Benutzer einen Teil eines Bildschirms wählen |
| `find-way` | `ffmpeg`, `source`: Welcher Weg funktioniert hier am besten? |
| `start` | `ffmpeg`, `way`, `coder`, `source`, `sounds`, `pointer`, `clicks`, `fps`, `quality` (0 bis 2), `mp4`, `path`, `keep` (nicht 0: Nur so viele der letzten Minuten werden aufbewahrt) |
| `pause`, `go-on`, `stop` | `stop` schließt die Datei ab, nichts wird weggeworfen (mit `keep`: Was nicht gespeichert wurde, ist weg) |
| `save` | `path`: die letzten Minuten in diese Datei, und das Aufbewahren geht weiter |

| Vom Programm: `type` | Felder |
|---|---|
| `sources` | `sources`: eine Liste, jede mit ihrem `name`; die Bildschirme zuerst |
| `microphones` | `microphones`: eine Liste mit `id` und `name` |
| `cameras` | `cameras`: eine Liste mit `id` und `name` |
| `no-camera` | `reason`: Sie kann nicht (mehr) gezeigt werden |
| `area` oder `no-area` | `source` |
| `way` oder `no-way` | `way`, `coder` |
| `progress` | `seconds`, `bytes`, `lost` (Bilder) |
| `paused`, `goes-on` | |
| `silent` | `text`: eine Spur ohne Ton, und warum |
| `recorded` oder `failed` | `path` oder `reason`: das Ende |
| `saved` oder `not-saved` | `path` oder `reason`, nach `save` |
| `ended` | nach `stop`, mit `keep` |

Eine Quelle ist `{"kind":"screen","handle":1,"x":0,"y":0,"width":1920,"height":1080}`, dasselbe mit `area`, `{"kind":"window","handle":1,"process":2}` oder
`{"kind":"camera","id":"..."}`.
Ein Ton ist `{"name":"...","kind":"computer"}`, `{"name":"...","kind":"program","process":2}` oder `{"name":"...","kind":"microphone","id":"..."}`.

Endet die Eingabe während einer Aufnahme, schließt das Programm die Datei ab und beendet sich dann.

## Das Schneideprogramm

Ein Programm mit einem Teil `[cutter]` schneidet und wandelt um. Die Leiste und das Fenster gehören zu ExoMotion. Bisher gibt es nur eines, [plugins/cutter](../plugins/cutter); dieser Teil
kann sich noch ändern. Alle Nachrichten stehen in [talk_cutter.rs](../src/talk_cutter.rs).

| Von ExoMotion: `type` | Felder |
|---|---|
| `tools` | `ffmpeg`, `ffprobe`: immer zuerst |
| `look` | `paths` (Dateien und Ordner), `below` (auch die Ordner darin) |
| `keys` | `path`, `parts`: Wo würden sie beginnen, ohne neu zu komprimieren? |
| `cut` | `path`, `parts` (jeder `{"from":1.5,"to":3.0}`), `exact`, `together`, `word` (für den Namen), `otherwise` (ein Ordner, falls neben der Datei nichts geschrieben werden kann) |
| `convert` | `jobs` (jeder mit `path`, und mit `parts`, wenn nicht alles), `wishes`, `trial` (nur so viele Sekunden aus der Mitte), `otherwise` |
| `pause`, `go-on`, `skip`, `cancel` | überholen die Arbeit, die gerade läuft |

| Vom Programm: `type` | Felder |
|---|---|
| `looked`, am Ende `looked-all` | `path`, `about` |
| `keys` | `path`, `begins`: einer für jeden Teil |
| `progress` | `number` (welche Datei, ab 0), `value`, `all` (beide von 0 bis 1), `speed`, `left` (Sekunden; negativ: noch nicht bekannt), `bytes` (wie groß sie voraussichtlich wird) |
| `paused`, `goes-on` | |
| `file` | `number`, `end` (`done`, `skipped`, `failed`), `path`, `reason`, `notes`, `before`, `after` (Bytes) |
| `finished` | alles vom letzten `look`, `cut` oder `convert` ist vorbei |

Endet die Eingabe, hört es sofort auf; die unfertige Datei wird gelöscht.

## Andere Geräte und die Fernbedienung

Noch zwei besondere Programme dieses Projekts, mit einem Teil `[cast]` und `[remote]` in ihrer `plugin.toml`. Ihre Nachrichten stehen in
[talk_cast.rs](../src/talk_cast.rs) und [talk_remote.rs](../src/talk_remote.rs); sie können sich noch ändern.

- [plugins/cast](../plugins/cast) findet Chromecasts und Fernseher (DLNA) im eigenen Netz, gibt ihnen die Datei, die gerade läuft, und meldet, wie weit
  sie sind. Nur diese Datei wird herausgegeben, nur an dieses Gerät, unter einer zufälligen Adresse; was das Gerät nicht kennt, wandelt ffmpeg beim Abspielen um.
- [plugins/remote](../plugins/remote) meldet, was auf einem Handy gedrückt wird. Es antwortet nur Geräten im eigenen Netz und normalerweise nur mit einem Code. Die Zugänge
  (`ways` in der Nachricht `start`), jeder lässt sich ausschalten:
  - `kodi` (Port 8080, `POST /jsonrpc`): der Teil von Kodis JSON-RPC, der das Abspielen betrifft, über HTTP mit einem Passwort. Die Bibliothek ist leer; TCP 9090 wird nicht angeboten, weil es kein Passwort kennt.
  - `vlc` (Port 8080, `/requests/status.xml`, `playlist.xml`, auch als `.json`): die Web-Schnittstelle von VLC. `browse` ist leer und `in_play` tut nichts: Es werden keine Dateien gezeigt oder geöffnet.
  - `mpd` (Port 6600): das Textprotokoll des Music Player Daemon, mit `password` und `idle`. Die Warteschlange ist die Liste von ExoMotion.
  - `mpc` (Port 13579): die Web-Schnittstelle von MPC-HC. Sie kennt kein Passwort, deshalb ist sie aus, bis jemand sie haben möchte.
  - `page` (Port 8010, nicht unter Windows): eine eigene Seite für den Browser des Handys, mit einem QR-Code.

  Ist ein Port belegt, wird einer der nächsten drei verwendet; `opened` sagt, welcher. Anfragen von Webseiten anderer Orte werden abgelehnt.
