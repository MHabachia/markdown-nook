# 0003: MarkItDown mit Python mitliefern

Stand: 2026-12-22 · Status: angenommen, ersetzt [0001](0001-markitdown.md)

## Kontext
Der Import brauchte bisher eine Installation im Terminal. Das schließt Nutzer aus, die damit nicht arbeiten.
Seit [0002](0002-updates.md) lassen sich Sicherheitsupdates schnell verteilen.

## Alternativen
- **Mit PyInstaller packen:** kleiner, wird aber häufiger fälschlich als Schadsoftware erkannt.
- **Beim ersten Import nachladen:** die App bleibt klein, braucht aber eigenen Code zum Laden, Prüfen und
  Aktualisieren und beim ersten Import eine Internetverbindung.

## Entscheidung
Ein Skript stellt je System einen Ordner aus `python-build-standalone` und MarkItDown zusammen. Python und
alle Bibliotheken haben feste Versionen und Prüfsummen. Der Ordner liegt als Ressource in der App. Python läuft
isoliert vom System (`-I`) und schreibt nichts in den App-Ordner (`-B`). Aufruf, Übergabe über die
Standardeingabe und Grenzen bleiben wie in 0001. Ein getrennt installiertes MarkItDown wird nicht mehr benutzt.

## Folgen
- Der Import geht ohne Einrichtung und überall mit derselben, geprüften Version.
- Download und jedes Update wachsen von 3 MB auf etwa 90 MB, installiert sind es knapp 300 MB.
- Schwachstellen in Python oder den Bibliotheken erfordern eine neue App-Version. Vor jedem Release sind die
  Versionen zu prüfen.
- MarkItDown läuft weiterhin ohne Sandbox mit den Rechten des Nutzers.
