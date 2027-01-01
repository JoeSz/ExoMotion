# Einen Skin erstellen

Sprachen: [English](skins.md) · [Magyar](skins.hu.md) · Deutsch

Ein Skin ändert die Farben und die Symbole des Programms. Er ist ein Ordner mit einer Datei `skin.toml` und, wenn Sie möchten, einem Ordner `icons`. Es steckt kein
Programm darin, nur Farben und Bilder. ExoImageViewer, ExoImageBrowser und ExoMotion lesen dasselbe Format, ein Skin funktioniert also in allen dreien.

Das Programm sucht solche Ordner in `skins` neben seiner Einstellungsdatei (**Einstellungen → Darstellung → Ordner öffnen**) und in `skins` neben dem Programm. Gibt es
in beiden einen Ordner mit demselben Namen, gilt der neben der Einstellungsdatei. Gewählt wird der Skin unter **Einstellungen → Darstellung**.

```
skins/
  midnight/
    skin.toml
    icons/
      document-open.svg
      media-playback-start.svg
```

### Oder eine einzige ZIP-Datei

`skins/midnight.zip` wirkt wie der Ordner `skins/midnight`: Packen Sie `skin.toml` und `icons` in eine ZIP-Datei und geben Sie diese eine Datei weiter. Niemand muss sie
entpacken, das Programm liest sie, wie sie ist, und schreibt nichts auf die Festplatte. Die Dateien dürfen ganz oben in der ZIP-Datei liegen oder alle in einem Ordner.
Liegt daneben ein Ordner mit demselben Namen, gilt der Ordner. Solange Sie einen Skin erstellen oder ändern, arbeiten Sie also im Ordner.
Eine ZIP-Datei darf bis zu 64 MB groß sein und kein Passwort haben.

## skin.toml

```toml
api = 1
name = "Midnight"
names = { hu = "Éjkék", de = "Nachtblau" }   # der Name in anderen Sprachen

[dark]                    # bei dunklem System; [light] bei hellem
window = "#141a26"        # der Hintergrund der Fenster
text   = "#e6ebf5"
field  = "#0e131c"        # Listen und Textfelder
button = "#1f2838"        # Knöpfe und erhabene Bereiche
accent = "#4c8dff"        # was ausgewählt ist, Links
border = "#2b3547"
canvas = "#0a0e15"        # um das Bild oder das Video herum

[icons]
one-color = true          # alle Symbole des Skins werden in der Textfarbe gezeichnet
```

- **Alles außer `api` und `name` kann fehlen.** Eine fehlende Farbe oder ein fehlendes Symbol bleibt wie ohne Skin.
- Mit `[light]` und `[dark]` folgt das Programm seiner Einstellung „Hell oder dunkel“. Gibt es nur eines davon, gilt immer dieses.
- Fehlen beide, ändert der Skin nur Symbole.
- Farben schreibt man `#rrggbb`. Der Text auf `accent` ist schwarz oder weiß, je nachdem, was besser lesbar ist.
- Im Vollbild bleibt es um das Video herum schwarz, egal was `canvas` sagt.
- Einen unbekannten Schlüssel übergeht das Programm. Ein Skin mit zu neuer `api` wird nicht verwendet, und die Einstellungen sagen das.

Unter Linux bekommen auch Knöpfe, Felder und Menüs die Farben des Skins. Unter Windows und macOS behalten sie die hellen oder dunklen Farben des Systems,
alles andere bekommt die des Skins.

## Symbole

Jedes Symbol ist eine eigene SVG-Datei in `icons`, höchstens 1 MB groß. **Der Name der Datei bestimmt, welches Symbol sie ersetzt.** Fehlt eine Datei oder ist
sie beschädigt, macht das nichts: Das Programm nimmt sein eigenes Symbol.

**Die Symbole eines Linux-Symbolsatzes (Papirus, Breeze, Adwaita …) lassen sich unverändert kopieren**, das Programm kennt ihre üblichen Namen:

- Kopieren Sie die Dateien selbst, ohne Ordner. Die Sätze haben für jede Größe einen Ordner; 22 oder 24 ist richtig: `cp -L /usr/share/icons/Papirus/22x22/actions/*.svg icons/`,
  Ordner und Laufwerke liegen in `places` und `devices`. `-L` kopiert die Bilder und nicht die Verweise, die viele davon nur sind.
- Dateien, die das Programm nicht kennt, schaden nicht.
- Sind alle Symbole des Satzes grau, schreiben Sie `one-color = true`, sonst sind sie in dunklen Fenstern kaum zu sehen.
- Ein Name darf auf `-symbolic` enden, wie bei GNOME. Gibt es beide, gilt der ohne.
- Achten Sie auf die Lizenz des Satzes, wenn Sie den Skin weitergeben.

Die Symbole werden zwischen 16 und 48 Pixeln groß gezeigt. Zeichnen Sie sie also auf ein Quadrat von 24 oder 32 und lassen Sie kleine Einzelheiten weg.

Mit `one-color = true` zählt nur die Form der Symbole: Sie werden in der Textfarbe gezeichnet, hell auf dunkel und dunkel auf hell.

Die Symbole von ExoMotion:

| Datei (ohne `.svg`) | Wo | Geht auch |
|---|---|---|
| `audio-volume-high` | Lautstärke | `audio-volume-medium`, `audio-volume` |
| `audio-volume-muted` | der Ton ist aus | |
| `audio-x-generic` | Musik ohne Cover | `music` |
| `document-open` | öffnen | |
| `document-save` | Liste speichern | |
| `list-add` | zur Liste hinzufügen | |
| `media-playback-pause` | Pause | |
| `media-playback-start` | abspielen | |
| `media-playback-stop` | Stopp | |
| `media-playlist-repeat` | die Liste wiederholen | `media-repeat-all` |
| `media-playlist-repeat-song` | eine Datei wiederholen | `media-playlist-repeat-one`, `media-repeat-single` |
| `media-playlist-shuffle` | zufällige Reihenfolge | `media-shuffle` |
| `media-seek-backward` | einige Sekunden zurück | |
| `media-seek-forward` | einige Sekunden vor | |
| `media-skip-backward` | vorherige Datei | |
| `media-skip-forward` | nächste Datei | |
| `only-picture` | nur das Video, ohne Leisten | `video-x-generic` |
| `pencil` | ändern | `edit-rename` |
| `view-fullscreen` | Vollbild | |
| `view-restore` | Vollbild verlassen | |
| `view-media-playlist` | die Liste zeigen | `view-list-details`, `view-list` |
| `view-refresh` | erneut suchen | |
| `window-close` | schließen, entfernen | `dialog-close` |
| `color-picker` | Helligkeit und Farben | `color-select` |
| `draw-text` | Untertitel | `insert-text` |
| `edit-find` | Untertitel suchen | `magnifier` |
| `media-record` | Bildschirm aufnehmen | |
| `screenshot-all-monitors` | das Bild speichern | `applets-screenshooter`, `camera-photo` |
| `settings` | Einstellungen | `settings-configure`, `configure`, `preferences-system` |
| `transform-crop` | schneiden | `image-crop` |
| `show-menubar` | die Menüleiste | `application-menu`, `show-menu`, `open-menu` |
| `folder` | einen Ordner öffnen | `folder-video`, `folder-videos` |

Das Fenster der Einstellungen zeigt bei jedem Skin Liniensymbole in der Farbe des Textes. Möchte ein Skin dort andere, bringt er sie unter diesen Namen mit: `page-general`, `page-look`, `page-toolbar`, `page-keys`, `page-playback`, `page-subtitles`, `page-storage`, `page-video`, `page-system`, `page-status`, `page-plugins`, `page-record`, `page-cut`, `page-cast`, `page-remote`, `page-other`.

Die Farben kann auch der Benutzer in den Einstellungen ändern. Das steht in den Einstellungen des Programms (`[own-colors."ORDNER".dark]`), nie in den Dateien des Skins.

Was ein Skin nicht mitbringt, kommt von den Symbolen von ExoMotion selbst: die farbigen von Papirus oder, mit `one-color = true` und in den Anordnungen „Einfach“ und „Schwebend“, schlichte in der Textfarbe. Das Logo des Programms wird nicht ersetzt.

## Ausprobieren

1. **Einstellungen → Darstellung → Ordner öffnen**, und legen Sie dort einen Ordner mit eigenem Namen an. (Eine Aktualisierung ersetzt die mitgelieferten Skins,
   ändern Sie also eine Kopie davon.)
2. **Erneut suchen** liest die Liste und den gewählten Skin neu, auch nachdem Sie eine Datei geändert haben.
3. Stimmt etwas in `skin.toml` nicht, steht der Grund unter der Liste.
