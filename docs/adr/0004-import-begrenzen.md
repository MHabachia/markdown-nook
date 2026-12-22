# 0004: Import auf vier Formate und feste Grenzen beschränken

Stand: 2026-12-22 · Status: angenommen, ergänzt [0003](0003-markitdown-mitliefern.md)

## Kontext
`python -m markitdown` behandelt die Dateiendung nur als Hinweis. Eine Datei mit der Endung `.docx` konnte auch
HTML, CSV, ein ZIP-Archiv oder ein Bild sein, und für Bilder startet MarkItDown ein installiertes ExifTool. Der
Speicher war nicht begrenzt: Eine Excel-Datei mit 2,5 MB brauchte 2,3 GB.

## Alternativen
- **Sandbox des Betriebssystems:** schützt am besten, braucht aber je System eine eigene Lösung.
- **Speicher von Rust aus begrenzen:** bräuchte unter Windows ein weiteres Paket.
- **`RLIMIT_AS`:** wirkt auf macOS nicht.

## Entscheidung
Das eigene Skript `src-tauri/python/convert.py` ersetzt den Aufruf von `-m markitdown`. Es prüft den Inhalt und meldet
nur den Konverter an, der zur Endung gehört. Es begrenzt den eigenen Speicher auf 2 GB: auf macOS mit einem Thread,
der den Prozess beendet, unter Windows mit einem Job Object. Eigene Rückgabewerte unterscheiden die Fehler.
Die Datei darf höchstens 100 MB groß sein, und der Prozess bekommt die Umgebungsvariablen des Nutzers nicht.

## Folgen
- Weniger fremder Code verarbeitet Dateien aus unsicheren Quellen, und ExifTool wird nicht mehr gestartet.
- Manche sehr großen Excel-Dateien, die früher durchliefen, werden abgelehnt.
- Der Thread auf macOS prüft alle 50 Millisekunden, die Grenze kann also kurz überschritten werden.
- Das Skript nutzt die Python-Schnittstelle von MarkItDown. Sie ist bei jeder neuen Version zu prüfen.
- MarkItDown läuft weiterhin ohne Sandbox mit den Rechten des Nutzers.
