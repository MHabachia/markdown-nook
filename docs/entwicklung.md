# Entwicklung

Alles zum Bauen, Testen und Veröffentlichen von [Markdown Nook](../README.md). Pfade gelten ab dem Hauptordner.

## Einrichten

| System | Voraussetzungen |
|---|---|
| macOS | Xcode Command Line Tools, [Rust](https://rustup.rs) ab 1.94, Node.js |
| Windows | Microsoft C++ Build Tools ("Desktopentwicklung mit C++"), Rust ab 1.94, Node.js |

```bash
npm install
npx tauri dev
```

`npx tauri dev` startet die App und baut sie bei Änderungen neu. Mit `--no-dev-server` gelten dabei
dieselben Sicherheitsregeln (Content Security Policy) wie in der fertigen App.

Für den Import beim Entwickeln einmal den Konverter bauen. Das lädt etwa 100 MB nach `src-tauri/converter/`:

```bash
node scripts/converter/build.mjs
```

## Tests

```bash
npm test
```

```bash
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Den echten Konverter mit je einer Datei pro Format prüft (nach `node scripts/converter/build.mjs`):

```bash
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
```

## Aufbau

| Pfad | Inhalt |
|---|---|
| `src/main.js` | Aktionen, Zustand und Anzeige |
| `src/format.js` | Formatierung über die Werkzeugleiste |
| `src/settings.js` | Einstellungen laden, prüfen und speichern |
| `src/i18n.js` | Texte der Oberfläche auf Deutsch und Englisch |
| `src/words.js` | Wortzahl |
| `src/preview.js` | Markdown nach HTML, Regeln für Links und Bilder |
| `src/vendor/` | `markdown-it` 15.2.0 (MIT), unveränderte Browser-Fassung; Lizenz der Symbole (Tabler Icons, MIT) |
| `src-tauri/src/document.rs` | Laden und Speichern |
| `src-tauri/src/commands.rs` | Befehle für die Oberfläche, Dialoge |
| `src-tauri/src/convert.rs` | Import mit MarkItDown |
| `src-tauri/src/updates.rs` | Updates suchen und installieren |
| `src-tauri/src/images.rs` | Zugriff auf lokale Bilder |
| `src-tauri/src/quit.rs` | Nachfrage beim Beenden durch macOS |
| `src-tauri/src/navigation.rs` | Links im Standardbrowser öffnen |
| `src-tauri/src/menu.rs` | Menü und Tastenkürzel |
| `src-tauri/src/texts.rs` | Texte für Menü, Dialoge und Fehlermeldungen auf Deutsch und Englisch |
| `src-tauri/python/convert.py` | Umwandlung im mitgelieferten Python: Inhalt prüfen, Speicher begrenzen |
| `scripts/converter/` | Python und MarkItDown für das Paket zusammenstellen und prüfen |
| `scripts/update-manifest.mjs` | Update-Datei `latest.json` für das Release |
| `docs/adr/` | Wichtige Entscheidungen mit Begründung |

`markdown-it` wird von Hand aktualisiert: `npm pack markdown-it@<version>` ausführen und
`dist/browser/markdown-it.esm.min.mjs` als `src/vendor/markdown-it.mjs` übernehmen.
Danach `MARKDOWN_IT_VERSION` in `src/preview.js` anpassen; `npm test` prüft, ob beides zusammenpasst.

### Texte und Sprachen

Neue Texte gehören immer in beide Sprachen: Oberfläche in `src/i18n.js`, Menü und Dialoge in
`src-tauri/src/texts.rs`. Fehlt eine Übersetzung oder ist ein Text der Oberfläche unbenutzt, schlägt
`npm test` fehl; im Rust-Teil meldet das der Compiler.

Eine weitere Sprache braucht zusätzlich je einen Eintrag in `src/settings.js` und `src/index.html`
und eine Regel in `resolveLanguage`.

## Release

GitHub Actions prüft jeden Pull Request und jeden Push auf `main`, außer wenn sich nur Doku ändert.
Ein Tag baut die Pakete für Windows und macOS (Apple-Chips), prüft den Import darin und legt ein Release als
Vorabversion an.

Vorher per Pull Request die Version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` und `package.json`
samt Lockfiles anpassen und den [Änderungsverlauf](../CHANGELOG.md) ergänzen. `main` nimmt keine direkten Pushes an.
Danach auf `main`, mit der neuen Version statt `X.Y.Z`:

```bash
git tag vX.Y.Z && git push origin vX.Y.Z
```

Tags `v*` lassen sich nicht verschieben oder löschen, und die Dateien eines Release nicht austauschen. Ein Fehler
braucht deshalb eine neue Version.

Vor dem Signieren wartet der Lauf auf deine Freigabe in der GitHub-Umgebung `release`.

Auf dem Mac dabei von Hand prüfen, ob die App mit ungespeichertem Text beim Beenden über das Dock-Symbol nachfragt.
Das hängt vom Aufbau einer fremden Bibliothek ab, siehe [ADR 0005](adr/0005-beenden-auf-macos.md).

Vorabversionen erreichen niemanden über die Update-Suche. Nach der Prüfung von Hand wird das Update so an
alle verteilt:

```bash
gh release edit vX.Y.Z --prerelease=false --latest
```

Hat GitHub gerade keinen freien Mac, bricht der Lauf nach etwa 15 Minuten ohne Release ab ("not acquired by
Runner"). Dann später nur die fehlgeschlagenen Teile neu starten, mit der Nummer des Laufs:

```bash
gh run rerun <Nummer> --failed
```

Betrifft das den Teil "Signieren", ist die Freigabe noch einmal nötig. Die Zwischenergebnisse liegen drei Tage bereit,
danach müssen alle Teile neu laufen.

### Python und MarkItDown aktualisieren

Vor jedem Release prüfen, ob es neue Versionen oder bekannte Schwachstellen gibt. Beides kommt nur mit einer
neuen App-Version zu den Nutzern.

- **MarkItDown und Bibliotheken:** Version in `scripts/converter/requirements.in` ändern, dann in diesem Ordner
  den Befehl aus dem Kopf von `requirements.txt` mit `--upgrade` ausführen (braucht [uv](https://docs.astral.sh/uv/)).
  Die erwartete Version von MarkItDown steht auch im Test in `convert.rs`.
- **Python:** `VERSION`, `RELEASE` und die Prüfsummen in `scripts/converter/build.mjs` ändern. Sie stehen bei
  [python-build-standalone](https://github.com/astral-sh/python-build-standalone/releases) in `SHA256SUMS`.

### Schlüssel für Updates

Updates sind signiert. Der öffentliche Schlüssel steht in `src-tauri/tauri.conf.json`, der private liegt
**nur** als Secret `TAURI_SIGNING_PRIVATE_KEY` (Passwort: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) bei GitHub und
in einer sicheren Kopie außerhalb des Repositorys. Die beiden Secrets liegen in der Umgebung `release`, nicht auf
Repository-Ebene. Geht der private Schlüssel verloren, bekommen installierte Apps keine Updates mehr. Einmalig erzeugen:

```bash
npx tauri signer generate -w ~/.tauri/markdown-nook.key
```

Ein lokaler Bau mit `npx tauri build` braucht den Schlüssel nicht, er erzeugt keine Update-Dateien. Er enthält
aber auch keinen Konverter. Mit Konverter und ohne Update-Dateien:

```bash
npx tauri build --config src-tauri/tauri.release.conf.json --config '{"bundle":{"createUpdaterArtifacts":false}}'
```
