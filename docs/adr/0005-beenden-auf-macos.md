# 0005: Vor dem Beenden durch macOS nachfragen

Stand: 2026-12-25 · Status: angenommen

## Kontext
Beim Beenden über das Dock-Symbol und beim Abmelden fragt macOS die App mit `applicationShouldTerminate:`. tao 0.38.0,
die Fensterbibliothek von Tauri 2.13.1, setzt diese Methode nicht um. Die App endete deshalb ohne Rückfrage, und
ungespeicherter Text ging verloren. `RunEvent::ExitRequested` kommt auf diesem Weg nicht, `RunEvent::Exit` zu spät.

## Alternativen
- **Auf tao warten:** Ein [Vorschlag](https://github.com/tauri-apps/tao/pull/1442) ist offen, ein Zeitpunkt nicht absehbar.
- **Eigene Kopie von tao:** müsste bei jeder neuen Version nachgezogen werden.
- **Automatische Sicherung:** hilft auch bei einem Absturz, legt aber Texte als Kopie ab und braucht Wiederherstellen
  und Aufräumen. Sie ersetzt die Nachfrage nicht.
- **macOS später antworten (`NSTerminateLater`):** Das Abmelden liefe nach der Antwort weiter. Die App liefe solange in
  einem Sondermodus und müsste sich auf einem anderen Weg beenden als sonst.

## Entscheidung
`src-tauri/src/quit.rs` ergänzt die Methode beim Start an der Klasse, die tao als Delegat verwendet. Ohne
ungespeicherte Änderungen endet die App sofort. Sonst bricht sie das Beenden ab und zeigt die vorhandene Frage; nach
"Speichern" oder "Nicht speichern" beendet sie sich selbst. Dafür ist `objc2` eine direkte Abhängigkeit, die über
Tauri schon enthalten war.

## Folgen
- Bei ungespeicherten Änderungen bricht macOS auch Abmelden, Neustart und Ausschalten ab. Der Nutzer startet sie danach neu.
- Das Projekt enthält `unsafe`-Code, beschränkt auf diese Datei.
- Ändert tao den Delegaten, kann die Nachfrage ausfallen. Sie ist deshalb vor jedem Release von Hand zu prüfen.
- Bringt tao die Methode selbst mit, bleibt dessen Fassung bestehen, und `quit.rs` kann entfallen.
- "Sofort beenden" und Abstürze bleiben ungeschützt, ebenso das Abmelden unter Windows.
