# ExoMotion: für Entwickler

Sprachen: [English](en.md) · [Magyar](hu.md) · Deutsch

Wie das Programm aufgebaut ist, wie man es startet und testet, und wie man etwas hinzufügt: eine Erweiterung, einen Skin, eine Sprache oder eine Änderung am Programm selbst. Was es für seine Benutzer tut, steht im
[Benutzerhandbuch](../guide/de.md).

| Ich möchte … | Hier steht es |
|---|---|
| … eine Funktion hinzufügen, ohne das Programm zu ändern | [Eine erste Erweiterung](#eine-erste-erweiterung), dann [Eine Erweiterung schreiben](../plugins.de.md) |
| … Farben und Symbole ändern | [Einen Skin erstellen](../skins.de.md) (ohne Programmieren) |
| … es in meine Sprache übersetzen | [Texte und Sprachen](#texte-und-sprachen) |
| … es bauen oder das Programm selbst ändern | [Bauen](#bauen) und alles danach |
| … einen Fehler melden | [Fehler und Vorschläge](#fehler-und-vorschläge) |

## Die Teile

Das Programm ist in Rust geschrieben, seine Fenster in [Slint](https://slint.dev), und [mpv](https://mpv.io) spielt die Videos ab. Es steckt kein Browser darin. Unter Linux zeichnet Qt die Knöpfe und Listen, unter Windows Slint selbst.

```mermaid
flowchart LR
    ui["ui/*.slint<br>die Fenster"] <--> app["src/app.rs, src/app/<br>verbindet Fenster und Arbeit"]
    app --> work["src/<br>die Arbeit, ohne Fenster"]
    work --> mpv["libmpv<br>wird beim Laufen geladen"]
    mpv --> picture["src/picture/<br>das Bild unter der Bedienung"]
    app <-->|JSON-Zeilen| plugins["plugins/<br>eigene Programme"]
    plugins --> ffmpeg["ffmpeg"]
```

| Ordner | Was darin ist |
|---|---|
| `ui/` | die Fenster; `main.slint` ist das Hauptfenster, in `words.slint` stehen die Texte, die Rust verwendet, in `layouts.slint` die sieben Anordnungen, in `theme.slint` Farben und Symbole |
| `src/app.rs`, `src/app/` | was geschieht, wenn man etwas anklickt: eine Datei für jedes Fenster oder Thema |
| `src/` | die Arbeit selbst, eine Datei je Thema: `player.rs` die Befehle für mpv, `memory.rs` was gemerkt wird, `keys.rs`, `web.rs`, `update.rs` … Die ersten Zeilen jeder Datei sagen, wofür sie da ist. |
| `src/picture/` | wie das Bild von mpv in das Fenster kommt: `qt.rs` unter Linux, `gl.rs` unter Windows |
| `src/main.rs`, `src/starter.rs` | nur die kleine Datei, die angeklickt wird. Unter Linux lädt sie das eigentliche Programm (eine Bibliothek, im Archiv `plugins/exomotion.app`) erst beim Start und kann deshalb auch dann etwas sagen, wenn Qt fehlt oder zu alt ist |
| `plugins/` | die mitgelieferten Erweiterungen und zwei Beispiele |
| `../exocommon` | das Fenster der Einstellungen und die Skins, für alle Exo-Programme gleich: [ein eigenes Repository](https://github.com/JoeSz/exocommon). Was sich einstellen lässt, steht in `src/app/options.rs` |
| `lang/` | die Übersetzungen |
| `docs/` | das Benutzerhandbuch, diese Seiten, die Anleitungen für Erweiterungen und Skins |
| `packaging/` | die Skripte, die die Archive und das AppImage erstellen |

### Wie ein Video auf den Bildschirm kommt

1. `src/mpv.rs` lädt libmpv, wenn das Programm startet. Fehlt es, kann das Fenster das trotzdem sagen und es holen.
2. `src/player.rs` gibt mpv seine Befehle und erfährt in einem eigenen Thread, was geschieht. Das Fenster liest diesen Zustand zehnmal in der Sekunde.
3. mpv zeichnet mit seiner Render-Schnittstelle in das Fenster, unter die Bedienung: unter Linux in ein `QOpenGLWidget`, unter Windows, bevor Slint zeichnet.
4. HDR auf einem HDR-Monitor ist die Ausnahme: Unser Fenster kann es nicht ausgeben. Im Vollbild kommt das Bild dann in ein Fenster von mpv, und mpv zeichnet dort auch die Leiste (`src/hdr.rs`, `src/drawn_bar.rs`).

**Im Thread des Fensters läuft nichts Langsames.** Dateien, Netze und andere Programme haben eigene Threads.

### Wie die Erweiterungen damit zusammenarbeiten

Aufnehmen, Schneiden, Fernseher, die Fernbedienung und Untertitel aus dem Internet sind eigene Programme. ExoMotion startet sie, und beide Seiten schreiben JSON, eine Nachricht je Zeile. Die Nachrichten stehen in `src/talk_*.rs`, und beide Seiten werden
damit kompiliert. Stürzt eine Erweiterung ab, läuft das Video weiter; endet ExoMotion während einer Aufnahme, schließt das Aufnahmeprogramm seine Datei trotzdem ab.

### Andere Programme

ffmpeg, yt-dlp und Deno sind nicht in den Paketen. `src/setup.rs` holt sie nach einer einzigen Frage: aus den Paketen des Systems oder von den Seiten ihrer Projekte, mit der Prüfsumme, die das Projekt veröffentlicht.

## Bauen

Nötig ist ein aktuelles stabiles Rust ([rustup](https://rustup.rs)). Unter Linux außerdem Qt 6 mit seinen privaten Header-Dateien und ein C++-Compiler; libmpv braucht man nur zum Starten.

Arch Linux:

```bash
sudo pacman -S --needed rustup base-devel clang pkgconf qt6-base qt6-svg qt6-wayland mpv ffmpeg
rustup default stable
git clone https://github.com/JoeSz/exocommon.git        # das Fenster der Einstellungen, neben ExoMotion
git clone https://github.com/JoeSz/ExoMotion.git
cd ExoMotion
QMAKE=/usr/bin/qmake6 cargo build --workspace
target/debug/exomotion film.mkv
```

Debian 13 und das Programm für Windows: Jeder Schritt steht in [.github/workflows/build.yml](../../.github/workflows/build.yml), mit den Namen aller Pakete. Auch das Programm für Windows wird unter Linux gebaut, mit `--target x86_64-pc-windows-gnu`
und MinGW.

Die Erweiterungen werden zusammen mit dem Programm gebaut, aber es sucht jedes neben sich in `plugins/NAME`, zusammen mit seiner `plugin.toml`, und die Skins in `skins`:

```bash
for p in recorder cutter cast remote subtitles; do
  mkdir -p target/debug/plugins/$p
  cp target/debug/$p plugins/$p/plugin.toml target/debug/plugins/$p/
done
cp -r ../exocommon/skins target/debug/
```

Die fertigen Archive erstellt `packaging/archives.sh ORDNER` nach `cargo build --release --workspace`, das AppImage `packaging/appimage.sh`.

Für die Suche nach Untertiteln brauchen Sie einen eigenen Schlüssel für [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) in der Datei `opensubtitles.key` neben `Cargo.toml`. Alles andere funktioniert ohne ihn.

## Testen

```bash
cargo test --workspace                                      # alle Tests
cargo test --lib keys                                         # nur die mit diesem Wort im Namen
cargo clippy --workspace --all-targets -- -D warnings       # darf nichts melden
cargo fmt --all
```

- Die Tests stehen am Ende der Datei, zu der sie gehören. Kein Test braucht das Internet oder ein fremdes Video: Server werden nachgeahmt.
- Der Test mit der Marke `ignored` braucht die Dateien einer echten Veröffentlichung; der Grund steht daneben.

Nützlich beim Ausprobieren:

| Variable | Wirkung |
|---|---|
| `EXOMOTION_SETTINGS=DATEI` | andere Einstellungen als Ihre eigenen; auch Erweiterungen, Skins und das Gemerkte liegen dann neben dieser Datei |
| `EXOMOTION_MPV=DATEI` | dieses libmpv |
| `EXOMOTION_MPV_LOG=DATEI` | alles, was mpv meldet, auch jeder unserer Befehle |
| `EXOMOTION_MPV_OPTIONS="a=b c=d"` | weitere Optionen für mpv |
| `EXOMOTION_TRY_VERSION=0.1.0` | die Suche nach einer neueren Version hält diese für eine alte |

## Eine erste Erweiterung

Eine Erweiterung lässt sich in jeder Sprache schreiben. Diese ist in Python, für Linux, und sagt, wie groß die offene Datei ist.

1. **Einstellungen → Erweiterungen → Ordner öffnen.** Legen Sie dort einen Ordner `file-size` an.
2. Legen Sie eine Datei `plugin.toml` hinein:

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

3. Und daneben das Programm `file-size`, das ausführbar sein muss (`chmod +x file-size`):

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

4. **Erneut suchen**, einschalten, ein Video öffnen, dann **Datei → Erweiterungen → How large is it?**

![Die neue Erweiterung hat geantwortet](../pictures/plugin-de.webp)

Jede Nachricht und die zweite Art von Erweiterung (eine Bibliothek, die in das Programm geladen wird) finden Sie in **[Eine Erweiterung schreiben](../plugins.de.md)**. Als Anfang eignen sich die Ordner [plugins/example-program](../../plugins/example-program) und
[plugins/example-library](../../plugins/example-library); beide bestehen aus einer einzigen Quelldatei.

![Die Seite der Erweiterungen](../pictures/plugins-de.webp)

## Skins

Ein Skin ist ein Ordner oder eine Zip-Datei mit einer `skin.toml` und, wenn Sie möchten, einigen Symbolen: Farben und Bilder, kein Programm. Derselbe Skin funktioniert in ExoImageViewer, ExoImageBrowser und ExoMotion. Die Symbole eines Linux-Symbolsatzes lassen sich unverändert kopieren.
Alles darüber: **[Einen Skin erstellen](../skins.de.md)**.

## Texte und Sprachen

Die Texte im Quellcode sind englisch (`@tr("…")` in `ui/*.slint`). Die Übersetzungen stehen in `lang/SPRACHE/LC_MESSAGES/exomotion.po` und werden in das Programm eingebaut.

Eine neue Sprache:

1. Kopieren Sie `lang/de` nach `lang/KÜRZEL` (zwei Buchstaben) und übersetzen Sie die Zeilen `msgstr`. `{}` steht für etwas, das eingesetzt wird; es muss bleiben.
2. Übersetzen Sie den Text `en` mit den zwei Buchstaben Ihrer Sprache: Daran erkennt das Programm, welche Untertitel es zuerst nehmen soll.
3. Nehmen Sie den Namen der Sprache in die Liste in `ui/settings.slint` auf und ihr Kürzel in `LANGUAGES` in `src/settings.rs`. Gibt es auch ein Benutzerhandbuch in Ihrer Sprache, öffnet es `show_guide` in `src/app/about.rs`.
4. Namen von Tasten, die anders geschrieben werden (Ctrl, Strg), stehen in `shown` in `src/keys.rs`.
5. Bauen Sie das Programm und sehen Sie sich die Einstellungen und die Menüs an: Lange Wörter dürfen nicht abgeschnitten sein.

In den Texten sagt das Ungarische „te“, das Deutsche „Sie“. Das Benutzerhandbuch und die Seiten für Entwickler haben in jeder Sprache dieselben Kapitel.

## Das Programm ändern

- Erklären Sie das Warum in einem Kommentar, wenn der Code allein es nicht sagt; Kommentare sind englisch.
- Eine Datei des Benutzers wird nie überschrieben. Neue Dateien bekommen einen eigenen Namen, und was nicht fertig geworden ist, wird gelöscht.
- Nichts geht ins Internet, wenn der Benutzer nicht darum gebeten hat.
- Ein neueres Programm muss eine ältere Einstellungsdatei lesen können und umgekehrt: Neue Felder haben einen üblichen Wert.
- `cargo fmt`, clippy und die Tests müssen durchlaufen; GitHub probiert das alles bei jedem Push.

## Veröffentlichungen

1. Die neue Version kommt in `Cargo.toml`, was neu ist, in `packaging/notes.md`.
2. Pushen Sie `main` und warten Sie, bis der Bau grün ist.
3. Pushen Sie den Tag `vVERSION`. GitHub baut dann die Archive und das AppImage unter Debian 13, probiert sie aus und erstellt die Veröffentlichung mit ihren Prüfsummen.

## Fehler und Vorschläge

Auf der [Seite für Issues](https://github.com/JoeSz/ExoMotion/issues). Hilfreich sind:

- die Version (**Hilfe → Über ExoMotion**) und das System, unter Linux auch X11 oder Wayland und welches Paket
- was Sie getan haben, was geschah und was Sie erwartet haben
- bei einem gestörten Bild: was unter **Einstellungen → Video** bei „Jetzt“ steht, und ob es mit dem Prozessor genauso ist
- nach einem Absturz die Datei `crash.txt` neben den Einstellungen (Linux `~/.config/exomotion`, Windows `%APPDATA%\exomotion`)

Bitte hängen Sie keine Filme an, die jemand anderem gehören.
