# ExoMotion

[English](README.md) · [Magyar](README.hu.md) · Deutsch

![Das Hauptfenster, halb hell und halb dunkel](docs/pictures/main-de.webp)

Ein Videoplayer für Linux und Windows, der auch den Bildschirm aufnimmt, schneidet und umwandelt. Er spielt fast alles ab, denn das Abspielen übernimmt [mpv](https://mpv.io). Sie müssen nichts
installieren: entpacken und starten.

### [📖 Benutzerhandbuch](docs/guide/de.md) · [🛠 Für Entwickler](docs/developer/de.md) · [⬇ Herunterladen](#herunterladen)

- **Ihre Knöpfe, Ihre Tasten, Ihr Aussehen.** Acht Anordnungen für die Bedienung, 17 Skins, eine Menüleiste und eine Symbolleiste, die sich ausblenden lassen. Sie wählen die Knöpfe und ihre Reihenfolge. Die Tasten sind die von VLC, und jede lässt sich ändern.
- **Er merkt sich alles.** Wo Sie aufgehört haben, die Tonspur, die Untertitel, die Bildeinstellungen und die Lesezeichen jedes Videos, auch wenn es inzwischen anders heißt. Nur auf Ihrem Computer.
- **Er holt sich, was er braucht.** Fehlt ein anderes Programm (yt-dlp für Videoportale, ffmpeg zum Aufnehmen), fragt er einmal und richtet es dann selbst ein.
- **Frei und quelloffen.** GPL-3.0, keine Werbung, kein Konto, keine Datensammlung. Das Netz nutzt er nur für das, worum Sie ihn bitten. Deutsch, Englisch und Ungarisch.

## So sieht er aus

| Sieben weitere Anordnungen, auch ganz ohne Leisten | Skins mit eigenen Farben und Symbolen |
|---|---|
| ![Die sieben Anordnungen](docs/pictures/layouts.webp) | ![Vier der Skins](docs/pictures/skins.webp) |
| **Schneiden, ohne neu zu komprimieren** | **Ganze Ordner umwandeln** |
| ![Teile eines Films markieren](docs/pictures/cut-de.webp) | ![Das Fenster zum Umwandeln](docs/pictures/convert-de.webp) |
| **Den Bildschirm aufnehmen** | **Ihre eigenen Knöpfe** |
| ![Das Fenster der Aufnahme](docs/pictures/recorder-de.webp) | ![Die Knöpfe in den Einstellungen](docs/pictures/buttons-de.webp) |
| **Farben, Schärfe, weniger Rauschen** | **Untertitel, wie sie Ihnen gefallen** |
| ![Das Feld für das Bild](docs/pictures/picture-de.webp) | ![Das Feld für die Untertitel](docs/pictures/subtitles-de.webp) |

## Was er kann

Die Überschriften führen zur ausführlichen Beschreibung im [Benutzerhandbuch](docs/guide/de.md).

| | |
|---|---|
| **[Abspielen](docs/guide/de.md#erste-schritte)** | Dateien, Ordner, Wiedergabelisten, Musik mit ihrem Cover; Geschwindigkeit, Kapitel, ein Bild vor oder zurück, einen Abschnitt wiederholen, kleine Vorschaubilder über der Zeitleiste |
| **[Fortsetzen](docs/guide/de.md#wo-war-ich)** | Fragt, ob es dort weitergehen soll, wo Sie aufgehört haben; Lesezeichen; alles wird für jedes Video einzeln gemerkt |
| **[Videoportale und Livestreams](docs/guide/de.md#videoportale-und-livestreams)** | YouTube und viele andere (mit yt-dlp), Livestreams, Webradio; speichert ein Video, oder einen Stream, während er läuft |
| **[Bild](docs/guide/de.md#bild)** | Helligkeit, Kontrast, Farben, Schärfe, weniger Rauschen; Zoom, Drehen, schwarze Balken abschneiden, anderes Seitenverhältnis, Streifen alter Aufnahmen entfernen, 3D-Filme; HDR |
| **[Ton](docs/guide/de.md#ton)** | Equalizer, leise und laute Stellen angleichen, Raumklang für Kopfhörer, Musik gleich laut, Dolby Digital und DTS unverändert an einen Verstärker |
| **[Untertitel](docs/guide/de.md#untertitel)** | Aus Dateien, zwei gleichzeitig, nach Gehör angepasst, Größe, Farbe und Schriftart |
| **[Aufnehmen](docs/guide/de.md#den-bildschirm-aufnehmen)** | Einen Bildschirm, einen Teil davon, ein Fenster oder die Kamera, mit Ton und Mikrofon auf eigenen Spuren; die letzten 1 bis 30 Minuten, nachträglich gespeichert |
| **[Schneiden](docs/guide/de.md#schneiden) und [Umwandeln](docs/guide/de.md#umwandeln)** | Ohne neu zu komprimieren oder genau auf das Bild; ganze Ordner mit x265, x264, AV1 oder der Grafikkarte; HDR10+ und Dolby Vision (Arten 8 und 10) bleiben erhalten |
| **[Fernseher](docs/guide/de.md#auf-dem-fernseher) und [Handys](docs/guide/de.md#vom-handy-aus)** | Spielt auf einem Chromecast oder einem DLNA-Fernseher; lässt sich mit den Apps für Kodi, VLC und MPD steuern, mit KDE Connect oder im Browser des Handys |
| **[Einstellungen](docs/guide/de.md#die-einstellungen-seite-für-seite)** | Anordnungen, Skins, Knöpfe, Tasten, Erweiterungen |

**Er ist noch jung.** Der Player ist fast vollständig. Die Aufnahme unter Linux, echtes HDR und das Abspielen auf Fernsehern sind neu und wurden erst auf wenigen Computern ausprobiert:
[Sagen Sie uns bitte](https://github.com/JoeSz/ExoMotion/issues), was nicht funktioniert.

## Herunterladen

Auf der [Seite der Veröffentlichungen](https://github.com/JoeSz/ExoMotion/releases/latest):

| System | Datei |
|---|---|
| Windows 10 / 11 | `exomotion-VERSION-windows-x86_64.zip`: entpacken, `exomotion.exe` starten; das Programm bietet an, mpv zu laden |
| Linux, alles in einer Datei | `exomotion-VERSION-linux-x86_64.AppImage`: ausführbar machen und starten |
| Linux, klein | `exomotion-VERSION-linux-x86_64.tar.gz`: braucht Qt 6 und das Paket `mpv` Ihres Systems und sieht aus wie Ihre anderen Qt-Programme |

- Beide Dateien für Linux brauchen glibc 2.39 oder neuer (Debian 13, Fedora 42, Ubuntu 25.04, Arch …).
- Die Dateien sind nicht signiert, deshalb kann Windows beim ersten Start warnen.
- **Einstellungen → System** trägt das Programm in das Menü der Arbeitsfläche und unter „Öffnen mit“ ein und entfernt es dort auch wieder. **Hilfe → Über ExoMotion** sucht nach einer neueren Version und installiert sie.
- Eine Version für macOS gibt es nicht.

### Erweiterungen

Aufnehmen, Schneiden und Umwandeln, Fernseher und die Fernbedienung sind Erweiterungen. Sie stecken in jedem Download und lassen sich einzeln ausschalten. Weitere gehören in den
Ordner, den **Einstellungen → Erweiterungen → Ordner öffnen** zeigt; wie man eine schreibt: [für Entwickler](docs/developer/de.md#eine-erste-erweiterung).

## Für Entwickler

**[Für Entwickler](docs/developer/de.md)**: [wie man es baut](docs/developer/building.de.md) auf Ubuntu, Fedora, Arch und für Windows, [wie der Quellcode aussieht](docs/developer/code.de.md), wie man es testet. Wie man etwas hinzufügt: [Erweiterungen](docs/plugins.de.md) in jeder Programmiersprache, [Skins](docs/skins.de.md)
ohne Programmieren, [Übersetzungen](docs/developer/de.md#texte-und-sprachen).

Es gehört zusammen mit [ExoImageViewer](https://github.com/JoeSz/ExoImageViewer) (Bilder ansehen und ändern) und [ExoImageBrowser](https://github.com/JoeSz/ExoImageBrowser)
(Fotos sortieren und suchen). Jedes der Programme funktioniert auch allein.

## Lizenz

GPL-3.0-or-later, siehe [LICENSE](LICENSE). Die farbigen Symbole stammen von [Papirus](https://github.com/PapirusDevelopmentTeam/papirus-icon-theme) (GPL-3.0) oder sind ihnen nachgezeichnet. Die Skins haben eigene
Lizenzen, jede liegt im Ordner ihres Skins.
