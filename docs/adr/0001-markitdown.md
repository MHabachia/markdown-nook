# 0001: MarkItDown als getrennt installiertes Programm

Stand: 2026-12-22 · Status: ersetzt durch [0003](0003-markitdown-mitliefern.md)

## Kontext
Der Editor soll Word, PowerPoint, Excel und PDF nach Markdown umwandeln. MarkItDown kann das, braucht
aber Python (3.10 bis 3.14) und mehrere Bibliotheken.

## Alternativen
- **Mit Python in die App packen:** funktioniert sofort, macht die Pakete aber deutlich größer, braucht einen
  eigenen Bau je System, und Sicherheitsupdates kommen nur mit einer neuen App-Version.
- **Die App installiert es selbst:** bequem, aber die App würde Code aus dem Internet laden und starten.

## Entscheidung
Nutzer installieren MarkItDown selbst. Die App startet es als eigenen Prozess und übergibt die Datei über
die Standardeingabe, damit ein Dateiname nie als Option oder Internetadresse gelten kann. Als Argument
geht nur die Dateiendung mit. Plugins und Cloud-Dienste bleiben ausgeschaltet.

## Folgen
- Die App bleibt klein, und MarkItDown lässt sich unabhängig aktualisieren.
- Vor dem ersten Import ist eine Installation im Terminal nötig. Ohne sie erscheint ein Hinweis.
- Fehlerarten werden an den Namen der Ausnahmen in der Fehlerausgabe erkannt. Ändert MarkItDown diese
  Namen, erscheint nur noch die allgemeine Fehlermeldung.
- MarkItDown läuft ohne Sandbox mit den Rechten des Nutzers.
