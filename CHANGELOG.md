# Änderungsverlauf

Die Pakete liegen bei den [Releases](https://github.com/MHabachia/markdown-nook/releases).

## 1.2.0

**Schutz vor Datenverlust**
- Beim Speichern warnt die App, wenn ein anderes Programm die Datei geändert, gelöscht oder verschoben hat.
- Mac: Auch beim Beenden über das Dock-Symbol und beim Abmelden fragt die App nach ungespeicherten Änderungen.

## 1.1.1 (24.12.2026)

**Import**
- Der Inhalt muss zur Dateiendung passen. Umbenannte Bilder, HTML-Dateien und Ähnliches werden abgelehnt.
- Höchstens 100 MB große Dateien und 2 GB Arbeitsspeicher. Manche sehr großen Excel-Dateien werden dadurch
  abgelehnt.
- Eigene Meldungen für zu große Dateien, zu viel Arbeitsspeicher und ein falsches Format.

**Sicherheit**
- Links auf andere lokale Adressen öffnen im Browser statt im Fenster der App.
- Beim Speichern ist die Zwischendatei auf dem Mac nie für mehr Personen lesbar als das Original.
- Textdateien öffnen bis 20 MB, Bilder laden bis 50 MB.
- Updates werden getrennt vom Bauen signiert, erst nach einer Freigabe von Hand.

**Sonstiges**
- Die Programmdatei heißt `markdown-nook` statt `markdown-editor`. Einstellungen bleiben erhalten.

## 1.1.0 (22.12.2026)

Erste veröffentlichte Version:
- Live-Vorschau, Werkzeugleiste, helle und dunkle Darstellung, Deutsch und Englisch
- Import von Word, PowerPoint, Excel und PDF ohne weitere Installation
- Markdown-Dateien aus Finder und Explorer öffnen
- Updates direkt in der App
