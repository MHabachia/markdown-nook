# Markdown Nook

[![Neueste Version](https://img.shields.io/github/v/release/MHabachia/markdown-nook?label=Version)](https://github.com/MHabachia/markdown-nook/releases/latest)
[![Codeprüfung](https://img.shields.io/github/actions/workflow/status/MHabachia/markdown-nook/ci.yml?branch=main&label=Codepr%C3%BCfung)](https://github.com/MHabachia/markdown-nook/actions/workflows/ci.yml)
[![Systeme: macOS und Windows](https://img.shields.io/badge/Systeme-macOS%20%7C%20Windows-blue)](#installation)
[![Lizenz: MIT](https://img.shields.io/github/license/MHabachia/markdown-nook?label=Lizenz)](LICENSE)

Kleiner, schneller Markdown-Editor für macOS und Windows: links der Text, rechts die Live-Vorschau.

*A small Markdown editor with live preview for macOS and Windows. The app speaks English and German,
this documentation is in German.*

![Markdown Nook in heller Darstellung: links der Markdown-Text, rechts die formatierte Vorschau](docs/images/hell.jpg)

- **Live-Vorschau** mit Tabellen, Codeblöcken, Links und lokalen Bildern
- **Werkzeugleiste** zum Formatieren, ohne die Markdown-Zeichen auswendig zu kennen
- **Öffnen per Doppelklick**, wenn du Markdown Nook als Standard für Markdown-Dateien festlegst
- **Import** von Word, PowerPoint, Excel und PDF, ganz ohne Internet
- **Deutsch und Englisch**, helle und dunkle Darstellung, einstellbare Schriftgröße
- **Updates** direkt in der App, installiert wird nur auf Klick
- **Warnung** bei ungespeicherten Änderungen
- **Kein Konto, keine Werbung, kein Tracking**

<details>
<summary>Dunkle Darstellung ansehen</summary>

![Dasselbe Dokument in dunkler Darstellung](docs/images/dunkel.jpg)

</details>

**Stand:** Auf macOS und Windows von Hand geprüft. Vor jedem Release prüft GitHub zusätzlich die fertigen Pakete
beider Systeme mit allen Importformaten. Linux folgt später. Was sich geändert hat, steht im
[Änderungsverlauf](CHANGELOG.md).

## Installation

Die Pakete liegen beim [neuesten Release](https://github.com/MHabachia/markdown-nook/releases/latest):

| System | Datei |
|---|---|
| macOS mit Apple-Chip | `.dmg` öffnen und die App in den Ordner "Programme" ziehen |
| Windows (64 Bit) | `-setup.exe` ausführen |

Die Pakete sind nicht mit einem gekauften Zertifikat signiert. Windows und macOS warnen deshalb beim
ersten Start. Auf dem Mac lässt sich die App unter Systemeinstellungen > Datenschutz & Sicherheit freigeben.

### Updates

Die App sucht beim Start nach einer neuen Version und meldet sie in der Statuszeile.
Installiert wird erst nach einem Klick auf "Installieren und neu starten" in den Einstellungen, bei
ungespeichertem Text nach einer Rückfrage. Auf dem Mac muss die App dafür im Ordner "Programme" liegen.

Für die Suche ruft die App eine Datei bei GitHub ab, dabei wird die IP-Adresse übertragen. Das lässt sich
in den Einstellungen abschalten.

Die Pakete sind etwa 65 MB (Windows) und 100 MB (macOS) groß, weil sie Python und MarkItDown für den Import
enthalten.

## Bedienung

Die Werkzeugleiste enthält Neu, Öffnen, Importieren und Speichern, Knöpfe zum Formatieren, die Umschaltung zwischen
Text, Beides und Vorschau sowie die Einstellungen.
Ein zweiter Klick auf Fett, Kursiv, Code oder Liste nimmt die Formatierung zurück. Überschrift wechselt
bei jedem Klick die Ebene: 1, 2, 3, keine.

| Aktion | macOS | Windows |
|---|---|---|
| Neu | Cmd+N | Strg+N |
| Öffnen | Cmd+O | Strg+O |
| Importieren | Cmd+Umschalt+I | Strg+Umschalt+I |
| Speichern | Cmd+S | Strg+S |
| Speichern unter | Cmd+Umschalt+S | Strg+Umschalt+S |
| Vorschau ein-/ausblenden | Cmd+Umschalt+P | Strg+Umschalt+P |
| Einstellungen | Cmd+Komma | Strg+Komma |
| Beenden | Cmd+Q | Strg+Q |

Ein "•" im Fenstertitel und die Statuszeile zeigen ungespeicherte Änderungen an.

Hat ein anderes Programm die offene Datei geändert, gelöscht oder verschoben, fragt die App beim Speichern nach,
statt sie zu überschreiben.

### Dateien aus Finder und Explorer öffnen

Markdown Nook steht für `.md`, `.markdown`, `.mdown` und `.mkd` unter "Öffnen mit".

- **Mac, für alle Dateien:** Datei markieren, Cmd+I, unter "Öffnen mit" Markdown Nook wählen, "Alle ändern".
- **Windows, für alle Dateien:** Rechtsklick > "Öffnen mit" > "Andere App auswählen" > "Immer".

Auf dem Mac ersetzt die Datei das offene Dokument, bei ungespeichertem Text nach einer Rückfrage. Bei mehreren
Dateien öffnet sich nur die erste. Unter Windows öffnet jede Datei ein eigenes Fenster.

### Import

"Importieren" wandelt eine Datei (`.docx`, `.pptx`, `.xlsx`, `.pdf`) in ein neues, ungespeichertes Dokument um.
Die Ausgangsdatei bleibt unverändert. Während der Umwandlung ist der Text gesperrt; "Abbrechen" in der
Statuszeile behält den bisherigen Text.

- Das Layout geht teilweise verloren, eingebettete Bilder werden nicht übernommen.
- Bei PowerPoint steht vor jeder Folie ein Kommentar wie `<!-- Slide number: 1 -->`, den die Vorschau als Text zeigt.
- Eingescannte PDF-Dateien ohne Textebene ergeben keinen Text.
- Der Inhalt muss zur Dateiendung passen, und die Datei darf höchstens 100 MB groß sein.
- Nach 2 Minuten, bei mehr als 2 GB Arbeitsspeicher oder mehr als 20 MB Ergebnis bricht der Import ab. Das kann
  sehr große Excel-Dateien betreffen.

### Einstellungen

![Einstellungen mit Sprache, Darstellung, Schriftgröße, Startansicht, Updates und den Versionen der Bausteine](docs/images/einstellungen.jpg)

| Einstellung | Auswahl |
|---|---|
| Sprache | System, Deutsch, English |
| Darstellung | System, Hell, Dunkel |
| Schriftgröße | 11 bis 24 |
| Ansicht beim Start | Text, Beides, Vorschau |
| Beim Start nach Updates suchen | An, Aus |

Darunter zeigt "Technik" die Versionen der verwendeten Bausteine und ob das mitgelieferte MarkItDown für den Import bereit ist.
Ob es davon neuere Versionen gibt, prüft die App nicht.

Änderungen gelten sofort und bleiben gespeichert. Bei "System" ist die Sprache Deutsch auf deutschen
Systemen und sonst Englisch. Knöpfe in den Dateidialogen folgen immer dem Betriebssystem.

### Grenzen
- Nur Dateien in UTF-8 und bis 20 MB.
- Bilder werden nur aus dem Ordner der geöffneten Datei und dessen Unterordnern geladen,
  nicht aus dem Internet, und nur bis 50 MB. Dafür muss die Datei gespeichert sein.
- HTML in Markdown-Dateien wird als Text angezeigt.
- Links auf andere Dateien haben keine Funktion.
- Windows: Abmelden oder Herunterfahren fragt **nicht** nach ungespeicherten Änderungen.
- macOS: Bei ungespeicherten Änderungen bricht die Rückfrage Abmelden, Neustart und Ausschalten ab. Danach erneut auslösen.

## Sicherheit

Markdown-Dateien können aus fremden Quellen stammen. Deshalb gilt:
- Eingebettetes HTML und Skripte werden nicht ausgeführt.
- Die Oberfläche lädt nichts aus dem Internet (Content Security Policy).
- Nur der Rust-Teil geht ins Internet, und nur für Updates. Pakete ohne gültige Signatur für genau die
  angekündigte Version werden nicht installiert.
- Auf Dateien greift nur der Rust-Teil zu: auf solche, die im Dialog oder über das Betriebssystem
  geöffnet wurden, und auf Bilder aus dem Ordner der geöffneten Datei.
- Beim Import liest MarkItDown die gewählte Datei als eigener Prozess mit den Rechten des Nutzers, ohne
  Sandbox. Format, Größe, Zeit und Arbeitsspeicher sind begrenzt. Dateien aus unsicheren Quellen trotzdem besser
  nicht importieren und die App aktuell halten.
- Links öffnen nur mit `http`, `https` und `mailto`, und zwar im Standardprogramm.

## Entwicklung

Gebaut mit [Tauri 2](https://v2.tauri.app) und [markdown-it](https://github.com/markdown-it/markdown-it), ohne
Frontend-Framework und ohne Bundler. Den Import übernimmt [MarkItDown](https://github.com/microsoft/markitdown).

```bash
npm install
npx tauri dev
```

Voraussetzungen, Tests, Aufbau und Release stehen in [docs/entwicklung.md](docs/entwicklung.md), wichtige
Entscheidungen in [docs/adr](docs/adr). Fehler und Wünsche gern als
[Issue](https://github.com/MHabachia/markdown-nook/issues) melden, Schwachstellen bitte
[vertraulich](SECURITY.md).

## Lizenz

[MIT](LICENSE). Die Lizenzen der mitgelieferten Fremdbestandteile liegen in `src/vendor/`, die von Python,
MarkItDown und den Bibliotheken in der App im Ordner `converter`.
