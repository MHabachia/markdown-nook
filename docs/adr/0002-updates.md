# 0002: Updates über GitHub Releases mit eigener Signatur

Stand: 2026-12-22 · Status: angenommen

## Kontext
Neue Versionen mussten von Hand geladen und installiert werden. Die Pakete haben kein gekauftes Zertifikat.

## Alternativen
- **Nur auf neue Versionen hinweisen:** kein Schlüssel nötig, aber jede Aktualisierung bleibt Handarbeit.
- **App Stores:** Updates inklusive, dafür Kosten, Prüfung und Sandbox-Regeln, die den Import erschweren.
- **Eigener Update-Server:** erlaubt schrittweise Verteilung, muss aber betrieben werden.

## Entscheidung
Das offizielle Tauri-Plugin sucht in `latest.json` des neuesten normalen GitHub-Release. Vorabversionen zählen
dort nicht, ein Update wird also erst mit der Freigabe nach dem Handtest verteilt. Jedes Paket ist mit einem
eigenen Schlüssel signiert, und die Signatur gilt nur für genau eine Version (`requireSignedVersion`). Damit
lässt sich auch keine ältere Version als neue ausgeben. Suche und Installation laufen im Rust-Teil, die
Oberfläche hat weiterhin keinen Netzzugriff. Installiert wird nur auf Klick.

Beim Release entsteht das Programm zuerst ohne Zugriff auf den Schlüssel. Erst das Verpacken bekommt ihn,
damit ihn die Bauskripte fremder Pakete nicht lesen können.

## Folgen
- Geht der private Schlüssel verloren, bekommen installierte Apps keine Updates mehr. Wird er gestohlen,
  lassen sich zusammen mit Zugriff auf das Repository falsche Updates verteilen.
- Die Suche beim Start überträgt die IP-Adresse an GitHub. Sie ist abschaltbar.
