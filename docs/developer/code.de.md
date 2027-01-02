# ExoMotion: der Quellcode

Sprachen: [English](code.en.md) · [Magyar](code.hu.md) · Deutsch

Für alle, die den Quellcode zum ersten Mal öffnen: was wo liegt, was vom Start bis zum Bild geschieht, wem was gehört, und wo man mit einer Änderung anfängt. Ein kurzer Überblick steht unter [Für Entwickler](de.md), das Bauen
unter [Bauen](building.de.md).

- [Die Ordner](#die-ordner)
- [Vom Start zum Bild](#vom-start-zum-bild)
- [Ein Klick, und was daraus wird](#ein-klick-und-was-daraus-wird)
- [Die wichtigsten Typen](#die-wichtigsten-typen)
- [Die Threads](#die-threads)
- [Die Dateien im Einzelnen](#die-dateien-im-einzelnen)
- [Wo fange ich an?](#wo-fange-ich-an)

Drei Dinge vorweg:

- **Das Programm ist eine Bibliothek.** `src/main.rs` ist nur die Datei, die angeklickt wird; das Programm ist `src/lib.rs`. Unter Linux lädt die kleine Datei die Bibliothek erst beim Start, damit auch dann jemand etwas sagen kann, wenn Qt fehlt.
- **mpv spielt ab und hat seinen eigenen Zustand.** Das Programm gibt Befehle und hört zu. Das Fenster zeigt, was mpv gemeldet hat, nicht, was von ihm verlangt wurde. (Ausnahme sind Lautstärke und Stummschaltung: Mit ihnen wird sofort
  weitergerechnet, weil das Mausrad schneller ist als mpv.)
- **Die ersten Zeilen jeder Datei sagen, wofür sie da ist.** Wenn diese Seite und eine Datei sich widersprechen, hat die Datei recht.

## Die Ordner

| Ordner | Was darin ist |
|---|---|
| `src/` | die eigentliche Arbeit, eine Datei je Thema. Außer `app.rs` weiß hier kaum etwas vom Fenster |
| `src/app/` | was Fenster und Arbeit verbindet: eine Datei je Fenster oder Thema |
| `src/picture/` | wie das Bild von mpv ins Fenster kommt: ein Weg für Linux, einer für die anderen |
| `src/starter/` | das Meldungsfenster für den Fall, dass Qt oder eine andere Bibliothek fehlt (Linux) |
| `src/media_keys/` | die Medientasten: eine Datei für Linux, eine für Windows |
| `ui/` | die Fenster, in der Sprache von [Slint](https://docs.slint.dev); die Symbole liegen in `ui/icons/` |
| `plugins/` | die mitgelieferten Erweiterungen, jede ein eigenes Programm, und zwei Beispiele |
| `lang/` | die Übersetzungen; sie werden ins Programm eingebaut |
| `docs/` | das Benutzerhandbuch, die Seiten für Entwickler, und wie man Erweiterungen und Skins schreibt |
| `packaging/` | was die Archive und das AppImage erstellt, und der Text der nächsten Veröffentlichung (`notes.md`) |
| `.github/workflows/` | was GitHub bei jedem Push tut |
| `../exocommon` | ein eigenes Repository daneben: Einstellungsfenster, Menüs, Bedienelemente und Skins aller Exo-Programme |

`build.rs` macht aus den `.slint`-Dateien Rust, fügt die Übersetzungen ein und übersetzt unter Linux die wenigen Zeilen C++, die Qt braucht.

## Vom Start zum Bild

1. **`src/main.rs`** wird gestartet. Unter Linux lädt `src/starter.rs` die Datei `exomotion.app` (die Bibliothek) und ruft `exomotion_main` auf. Geht das nicht, sagt es, was fehlt, und bietet an, es zu installieren.
2. **`main` in `src/lib.rs`** liest die Einstellungen. Läuft ExoMotion schon, übergibt `src/one_instance.rs` die Dateien dorthin, und dieses hier endet.
3. **`run` in `src/app.rs`** erstellt das Fenster (`MainWindow`, aus `ui/main.slint`) und startet mpv: `Player::start` in `src/player.rs`. Dabei lädt `src/mpv.rs` libmpv. Ohne libmpv öffnet sich das Fenster trotzdem und sagt Bescheid.
4. **`picture::attach`** verbindet mpv und das Fenster. Unter Linux (`src/picture/qt.rs`) liegt ein `QOpenGLWidget` unter den Bedienelementen, in das mpv zeichnet. Sonst (`src/picture/gl.rs`) zeichnet mpv in das Fenster von Slint, unmittelbar bevor
   Slint seine Bedienelemente darüberlegt.
5. `run` erstellt die **`App`**, der ab jetzt alles gehört, und verbindet alle Callbacks des Fensters mit ihr. Es öffnet die Dateien der Befehlszeile und startet einen Timer.
6. mpv öffnet die Datei und dekodiert sie, wenn möglich auf der Grafikkarte. Ist ein Bild fertig, bittet es ums Neuzeichnen, und das Bild erscheint.
7. Währenddessen schreibt der Thread „mpv events“ in den `State`, was mpv meldet. **Zehnmal pro Sekunde** ruft der Timer `App::refresh` auf: Es kopiert den Zustand und setzt die Eigenschaften des Fensters.

Am Ende speichert `run`, was bleiben soll: zuerst, wo das Video verlassen wurde, und die Einstellungen, danach alles andere.

Die Ausnahme zu Schritt 4 ist HDR auf einem HDR-Monitor: Unser eigenes Fenster kann es nicht ausgeben. Im Vollbild zieht das Bild dann in ein Fenster von mpv um, und auch die Leiste zeichnet dort mpv (`src/hdr.rs`, `src/app/hdr.rs`,
`src/drawn_bar.rs`).

## Ein Klick, und was daraus wird

„Schwarze Balken abschneiden“, aus dem Menü oder mit der Taste C:

```mermaid
flowchart LR
    menu["ui/main.slint<br>Menü: root.act(Act.black-bars)"] --> act
    key["ui/main.slint<br>eine Taste wird gedrückt"] --> keys["src/keys.rs<br>welcher Befehl ist das?"] --> act["src/app.rs<br>App::act(Act)"]
    act --> subject["src/app/watching.rs<br>was es bedeutet"] --> player["src/player.rs<br>Befehl für mpv"] --> mpv["src/mpv.rs<br>libmpv"]
    mpv -->|Thread von mpv| state["State"] -->|zehnmal pro Sekunde| refresh["App::refresh<br>Eigenschaften des Fensters"]
```

Jeder Befehl ist ein Wert von `Act`, das in `ui/bar.slint` steht. Menüs, Knöpfe, Tasten und die Fernbedienung enden alle in derselben Funktion, `App::act`. Ein Befehl muss also nur einmal geschrieben werden.

## Die wichtigsten Typen

| Typ | Datei | Was es ist, und wem es gehört |
|---|---|---|
| `App` | `src/app.rs` | alles, was zum laufenden Programm gehört. Es gibt genau eine, im Thread des Fensters; die Callbacks teilen sie sich als `Rc<App>`. Ihre Teile liegen in `Cell` und `RefCell`. Die Funktionen sind auf `src/app/*.rs` verteilt |
| `MainWindow` | `ui/main.slint` | das Fenster. `App` hat nur einen schwachen Verweis darauf, es gehört `run` |
| `Player` | `src/player.rs` | die Befehle für mpv. `Arc<Player>`, weil auch der Thread von mpv ihn benutzt |
| `State` | `src/player.rs` | was gespielt wird: Datei, Position, Lautstärke, Spuren … `Player` hat ihn hinter einer Sperre, `player.state()` gibt eine Kopie |
| `Mpv` | `src/mpv.rs` | die Verbindung zu libmpv, nur hier werden dessen Funktionen aufgerufen. Gehört dem `Player` |
| `Settings` | `src/settings.rs` | `settings.toml`. Jedes Feld hat einen Standardwert, damit ältere und neuere Dateien lesbar sind |
| `Memory`, `Memo` | `src/memory.rs` | was zu jedem Video gemerkt wird: eine SQLite-Datei; `Memo` ist ein Video darin |
| `Look` | `src/look.rs` | wie das Bild aussieht; `options()` macht daraus die Optionen von mpv. Gespeichert wird es im `Memo` |
| `SubtitleLook` | `src/subtitles.rs` | dasselbe für die Untertitel |
| `Playlist` | `src/playlist.rs` | die Liste und ihre Reihenfolge. Sie kennt weder mpv noch das Fenster |
| `Act`, `Command` | `ui/bar.slint`, `src/keys.rs` | was man tun kann, und mit welchen Tasten |
| `Plugin`, `Worker` | `src/plugins.rs` | eine gefundene Erweiterung, und eine, die läuft |

Das meiste in `src/` ist so geschrieben, dass man es ohne Fenster und ohne mpv testen kann: `Look` liefert nur Namen und Werte, `Playlist` nur Zahlen. Die Tests stehen am Ende jeder Datei.

## Die Threads

| Thread | Was er tut |
|---|---|
| der des Fensters | alles in `src/app.rs` und `src/app/`. **Er darf nie warten**: nicht auf eine Datei, nicht aufs Netz, nicht auf mpv |
| „mpv events“ (`src/player.rs`) | wartet auf Neuigkeiten von mpv und schreibt sie in den `State` |
| „subtitles“ (`src/painter.rs`) | zeichnet die Untertitel mit Kasten. Er darf mpv fragen, wie breit eine Zeile ist, und mpv lässt sich Zeit |
| „previews“ (`src/preview.rs`) | ein zweites, kleines mpv für das Bild über dem Regler; nur, wenn die Maus dort war |
| für einen Moment | Dateien eines Ordners, Downloads, Wiedererkennen eines Videos, Schriften, andere Programme (`std::thread::spawn`, wo es gebraucht wird) |

Ein fertiger Thread übergibt sein Ergebnis auf eine von zwei Arten: durch einen Kanal, in den der Timer schaut, oder mit `upgrade_in_event_loop`, das etwas im Thread des Fensters ausführt. Auch mpv hat eigene Threads; von ihnen kommen hier nur
die Ereignisse an.

## Die Dateien im Einzelnen

### `src/`: das Abspielen

| Datei | Was sie tut |
|---|---|
| `player.rs` | der Zustand für das Fenster und die Befehle für mpv. Eine der größten; was mpv meldet, kommt in `State::take` an |
| `mpv.rs` | libmpv: laden, Befehle, Ereignisse, zeichnen. Alle `unsafe`-Aufrufe von mpv stehen hier |
| `load_mpv.rs` | Windows: holt libmpv und ffmpeg auf Knopfdruck |
| `decoder.rs` | wer das Video entpackt: Grafikkarte oder Prozessor |
| `look.rs` | Größe, Zoom, Drehen, Farben, Seitenverhältnis |
| `improve.rs`, `improve.glsl` | „Bild verbessern“: ein Programm für die Grafikkarte |
| `noise.rs` | Entrauschen, auf dieselbe Weise |
| `hdr.rs`, `drawn_bar.rs`, `shapes.rs` | echtes HDR in einem Fenster von mpv: ob es möglich ist, die dort gezeichnete Leiste, und unsere Symbole als Zeichnungen für mpv |
| `sound.rs` | Equalizer, Kanäle, leise und laute Stellen, Dolby Digital für einen Verstärker |
| `tracks.rs` | Spuren, Kapitel und Tongeräte, und ihre Namen in den Menüs |
| `subtitles.rs`, `painter.rs`, `fonts.rs` | das Aussehen der Untertitel, die vom Programm selbst gezeichneten, die Schriften |
| `preview.rs` | das kleine Bild über dem Regler |
| `info.rs`, `media.rs` | das Feld und das Fenster mit Angaben zur Datei |
| `files.rs`, `playlist.rs` | Dateien, Ordner, Listen (m3u); Reihenfolge, Wiederholen, Mischen |
| `memory.rs` | was zu jedem Video gemerkt wird |
| `web.rs`, `live.rs` | Adressen und yt-dlp; einen Livestream speichern |

### `src/`: das Programm darum herum

| Datei | Was sie tut |
|---|---|
| `lib.rs`, `main.rs`, `starter.rs` | der Start, siehe oben |
| `settings.rs` | die Einstellungen, und wo die Dateien liegen |
| `keys.rs`, `wheel.rs` | Tasten und Mausrad |
| `toolbar.rs` | die Knöpfe: welche es gibt, und welche Platz haben |
| `one_instance.rs` | ein zweiter Start übergibt seine Dateien |
| `integrate.rs` | das Menü des Desktops und „Öffnen mit“ |
| `media_keys.rs`, `hotkey.rs`, `hotkey_x11.rs`, `notify.rs` | Medientasten, eine Taste, die überall wirkt, Meldungen des Desktops |
| `setup.rs`, `update.rs`, `unzip.rs` | andere Programme holen, und eine neuere Version von diesem |
| `plugins.rs` | Erweiterungen finden, starten und beenden |
| `talk.rs`, `talk_*.rs` | die Nachrichten zwischen dem Programm und seinen Erweiterungen. Beide Seiten werden mit diesen Dateien übersetzt |
| `small_http.rs` | ein wenig HTTP für die Erweiterungen, die aus dem eigenen Netz angesprochen werden |

### `src/app/`: Fenster und Arbeit

| Datei | Was sie verbindet |
|---|---|
| `../app.rs` | der Start, `act` mit allen Befehlen, `refresh` |
| `watching.rs` | das geöffnete Video: weitersehen, Aussehen, Spuren, Lesezeichen, einzelne Bilder |
| `list.rs` | die Wiedergabeliste, und was am Ende einer Datei kommt |
| `panels.rs` | die Felder für Ton und Untertitel, und wo die Untertitel stehen |
| `bar.rs`, `skins.rs`, `tray.rs` | die Knöpfe, der Skin, das Symbol neben der Uhr |
| `options.rs`, `storage.rs` | die Einstellungen: was man einstellen kann, Seite für Seite. Das Fenster selbst ist in exocommon |
| `media.rs`, `about.rs`, `setup.rs` | die Fenster für Angaben zur Datei, „Über ExoMotion“, und die Frage vor einer Installation |
| `web.rs`, `subtitle_search.rs` | Adressen, Videos speichern, die Seite „Status“; die Website für Untertitel |
| `system.rs` | Medientasten, Befehle von außen, was ohne mpv zu tun ist |
| `hdr.rs` | das Bild im Fenster von mpv: wann es dorthin geht und wann es zurückkommt |
| `plugins.rs` | Erweiterungen von anderen: ihre Aktionen und Seiten |
| `recorder.rs`, `cutter.rs`, `cast.rs`, `remote.rs` | die vier mitgelieferten Erweiterungen, je eine Datei |

### `ui/`: die Fenster

| Datei | Was man sieht |
|---|---|
| `main.slint` | das Hauptfenster mit seinen Menüs. Die Menüs Video, Ton und Untertitel gibt es zweimal, in der Menüleiste und für die rechte Maustaste; ein Test vergleicht sie |
| `controls.slint`, `bar.slint` | Regler und Knöpfe der üblichen Anordnung; `Act` |
| `layouts.slint` | die anderen sieben Anordnungen |
| `controls_look.slint`, `counter.slint` | was hinter den Bedienelementen über dem Bild liegt; die Zeit |
| `flat_slider.slint`, `jump_slider.slint`, `icon_button.slint`, `parts.slint` | kleine Teile |
| `picture.slint`, `panels.slint` | die Felder für Bild, Ton, Untertitel und Fernseher |
| `playlist.slint`, `start_page.slint`, `cutter.slint` | die Liste, die Seite, wenn nichts geöffnet ist, die Leiste zum Schneiden |
| `recorder.slint`, `converter.slint`, `media.slint`, `plugins.slint`, `setup.slint`, `about.slint` | eigene Fenster |
| `settings.slint` | nur die Texte der Einstellungen |
| `theme.slint` | Farben und Symbole aller Fenster |
| `words.slint` | Texte, die die Rust-Seite braucht |

### `plugins/`

In jedem Ordner liegt eine `plugin.toml`, und `main.rs` liest Nachrichten des Programms und antwortet darauf.

| Ordner | Was er tut | Die größeren Dateien |
|---|---|---|
| `recorder/` | nimmt den Bildschirm auf | `plan.rs` was ffmpeg gesagt wird (nur Worte, gut getestet), `recording.rs` eine Aufnahme, `last_minutes.rs` eben Gesehenes behalten, `linux/` alles, was dort anders ist |
| `cutter/` | schneidet und wandelt um | `cut.rs`, `convert.rs`, `probe.rs` was in einer Datei ist, `run.rs` ffmpeg und sein Fortschritt |
| `cast/` | spielt auf Chromecasts und Fernsehern | `chromecast.rs`, `dlna.rs`, `search.rs` findet sie, `serve.rs` gibt die Datei heraus |
| `remote/` | die Fernbedienung | eine Datei je Art von App: `kodi.rs`, `vlc.rs`, `mpd.rs`, `mpc.rs`; `own_page.rs` die Seite für einen Browser |
| `example-film-card/`, `example-library/` | die beiden Arten von Erweiterungen, so kurz wie möglich | je eine einzige Datei |

## Wo fange ich an?

| Ich möchte … | Hier nachsehen |
|---|---|
| … einen Befehl hinzufügen | `Act` in `ui/bar.slint` → `COMMANDS` in `src/keys.rs` (Name und Taste; die Anzahl der Einträge steht über der Liste) → sein Name in `command` in `ui/words.slint` → was er tut: `App::act` in `src/app.rs`. In ein Menü: `ui/main.slint` |
| … einen Regler für das Bild hinzufügen | ein Feld in `Look` mit Standardwert und seine Option in `options()` (`src/look.rs`) → `LookValues` und das Feld in `ui/picture.slint` → `take_look` und `values` in `src/app/watching.rs` |
| … etwas anzeigen, das mpv noch weiß | sein Name in `DETAILS` in `src/player.rs`, dann `state.detail("name")` |
| … eine Einstellung hinzufügen | ein Feld in `Settings` (`src/settings.rs`), dann eine Zeile auf ihrer Seite in `src/app/options.rs` |
| … etwas zu jedem Video merken | `Memo` in `src/memory.rs`. Ältere Versionen müssen die Datenbank lesen können, deshalb bekommt Neues eine eigene Tabelle |
| … einen Text ändern | `@tr("…")` in `ui/`, und derselbe englische Text in `lang/*/LC_MESSAGES/exomotion.po` |
| … ändern, wie die Aufnahme oder das Schneiden ffmpeg aufruft | `plugins/recorder/plan.rs`, `plugins/cutter/convert.rs`; die Tests daneben zeigen den ganzen Befehl |
| … der Fernbedienung eine weitere App beibringen | eine neue Datei neben `plugins/remote/kodi.rs` |
| … das Einstellungsfenster, die Menüs oder die Skins ändern | in [exocommon](https://github.com/JoeSz/exocommon), für alle Exo-Programme zugleich |
| … etwas tun, ohne das Programm anzufassen | [eine Erweiterung](../plugins.de.md) |

Wenn Sie sehen möchten, was mpv gesagt wird, während Sie etwas ausprobieren: `EXOMOTION_MPV_LOG=/tmp/mpv.log`. Bevor Sie eine Änderung einreichen: [Testen](de.md#testen) und [Das Programm ändern](de.md#das-programm-ändern).
