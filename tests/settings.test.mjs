import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_SETTINGS, limitFontSize, loadSettings, saveSettings } from "../src/settings.js";

function storageWith(value) {
  const data = new Map([["settings", value]]);
  return { getItem: (key) => data.get(key) ?? null, setItem: (key, item) => data.set(key, item) };
}

test("behält gespeicherte Einstellungen", () => {
  const storage = storageWith(null);
  const settings = {
    language: "en",
    theme: "dark",
    startView: "text",
    updateCheck: "off",
    fontSize: 18,
  };
  saveSettings(storage, settings);
  assert.deepEqual(loadSettings(storage), settings);
});

test("übernimmt Einstellungen aus Version 0.2.0 ohne Sprache", () => {
  assert.deepEqual(loadSettings(storageWith('{"theme":"dark","fontSize":18}')), {
    ...DEFAULT_SETTINGS,
    theme: "dark",
    fontSize: 18,
  });
});

test("ersetzt fehlende, beschädigte und ungültige Werte", () => {
  for (const value of [null, "{kaputt", "null", "5", '{"language":"fr","theme":"rosa","fontSize":"groß"}']) {
    assert.deepEqual(loadSettings(storageWith(value)), DEFAULT_SETTINGS, String(value));
  }
  assert.equal(limitFontSize(5), 11);
  assert.equal(limitFontSize(99), 24);
});
