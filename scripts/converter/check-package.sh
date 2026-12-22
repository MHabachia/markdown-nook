#!/bin/bash
# Prüft den Konverter so, wie er bei Nutzern ankommt: aus der App (macOS) oder nach der
# Installation (Windows, nur in der CI). Aufruf: check-package.sh <Ordner "bundle">
set -euo pipefail
bundle=$(cd "$1" && pwd)

if [ "$(uname)" = Darwin ]; then
  app=$(echo "$bundle"/macos/*.app)
  export CONVERTER_DIR="$app/Contents/Resources/converter"
else
  # Doppelter Schrägstrich, weil Git Bash "/S" sonst in einen Pfad umwandelt.
  "$bundle"/nsis/*-setup.exe //S
  export CONVERTER_DIR="$LOCALAPPDATA\\Markdown Nook\\converter"
fi

cargo test --locked --manifest-path "$(dirname "$0")/../../src-tauri/Cargo.toml" -- --ignored

# Der Import darf nichts im App-Ordner ändern, sonst wäre die Signatur ungültig.
if [ "$(uname)" = Darwin ]; then codesign --verify --deep --strict "$app"; fi
