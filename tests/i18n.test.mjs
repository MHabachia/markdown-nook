import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import { resolveLanguage, textsFor } from "../src/i18n.js";
import { countWords } from "../src/words.js";

const read = (name) => readFile(new URL(`../src/${name}`, import.meta.url), "utf8");
const german = textsFor("de");
const english = textsFor("en");

test("beide Sprachen haben dieselben, nicht leeren Texte", () => {
  assert.deepEqual(Object.keys(german), Object.keys(english));
  for (const [key, text] of Object.entries(german)) {
    assert.equal(typeof text, typeof english[key], key);
    assert.ok(text && english[key], key);
  }
});

test("jeder Text wird verwendet und jeder verwendete Text existiert", async () => {
  const html = await read("index.html");
  const script = await read("main.js");
  const used = new Set([
    ...[...html.matchAll(/data-(?:text|label|hint)="([^"]+)"/g)].map((match) => match[1]),
    ...[...script.matchAll(/\btexts\.(\w+)/g)].map((match) => match[1]),
  ]);
  assert.deepEqual([...used].sort(), Object.keys(german).sort());
});

test("System folgt der Sprache des Betriebssystems, sonst Englisch", () => {
  assert.equal(resolveLanguage("system", "de"), "de");
  assert.equal(resolveLanguage("system", "de-AT"), "de");
  assert.equal(resolveLanguage("system", "fr-FR"), "en");
  assert.equal(resolveLanguage("system", undefined), "en");
  assert.equal(resolveLanguage("en", "de-DE"), "en");
});

test("zählt Wörter und nennt die Anzahl in beiden Sprachen", () => {
  assert.equal(countWords(""), 0);
  assert.equal(countWords("- E-Mail für 8,90 Euro\n\n| --- |"), 4);
  assert.equal(german.wordCount(0), "0 Wörter");
  assert.equal(german.wordCount(1), "1 Wort");
  assert.equal(german.wordCount(1200), "1.200 Wörter");
  assert.equal(english.wordCount(1), "1 word");
  assert.equal(english.wordCount(1200), "1,200 words");
});
