import assert from "node:assert/strict";
import { test } from "node:test";

import { formats } from "../src/format.js";

/** "«" und "»" umschließen die Auswahl, "¦" ist eine einzelne Schreibmarke. */
function apply(name, marked) {
  const caret = marked.indexOf("¦");
  const start = caret >= 0 ? caret : marked.indexOf("«");
  const text = marked.replace(/[¦«»]/g, "");
  const end = caret >= 0 ? caret : marked.indexOf("»") - 1;
  const edit = formats[name](text, start, end, "Spalte");
  const result = text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  const selected = result.slice(edit.selectFrom, edit.selectTo);
  const mark = edit.selectFrom === edit.selectTo ? "¦" : `«${selected}»`;
  return result.slice(0, edit.selectFrom) + mark + result.slice(edit.selectTo);
}

function check(name, cases) {
  for (const [before, after] of cases) assert.equal(apply(name, before), after, before);
}

test("Fett umschalten", () => {
  check("bold", [
    ["ein «Wort» hier", "ein **«Wort»** hier"],
    ["ein **«Wort»** hier", "ein «Wort» hier"],
    ["ein «**Wort**» hier", "ein «Wort» hier"],
    ["a« Wort »b", "a **«Wort»** b"],
    ["*«Wort»*", "***«Wort»***"],
    ["***«Wort»***", "*«Wort»*"],
    ["¦", "**¦**"],
    ["**¦**", "¦"],
  ]);
});

test("Kursiv umschalten, ohne Fett zu beschädigen", () => {
  check("italic", [
    ["«Wort»", "*«Wort»*"],
    ["*«Wort»*", "«Wort»"],
    ["**«Wort»**", "***«Wort»***"],
    ["***«Wort»***", "**«Wort»**"],
  ]);
});

test("Code in der Zeile und als Block", () => {
  check("code", [
    ["«x»", "`«x»`"],
    ["`«x»`", "«x»"],
    ["a\nb«c\nd»e\nf", "a\n```\n«bc\nde»\n```\nf"],
  ]);
});

test("Überschrift wechselt durch drei Ebenen", () => {
  check("heading", [
    ["a\nTi¦tel\nb", "a\n# Titel¦\nb"],
    ["# Titel¦", "## Titel¦"],
    ["## Titel¦", "### Titel¦"],
    ["### Titel¦", "Titel¦"],
    ["¦", "# ¦"],
    ["#Tag¦", "# #Tag¦"],
  ]);
});

test("Liste für alle berührten Zeilen", () => {
  check("list", [
    ["a«b\n\nc»d", "«- ab\n\n- cd»"],
    ["«- ab\n\n- cd»", "«ab\n\ncd»"],
    ["«- a\nb»", "«- a\n- b»"],
    ["¦", "- ¦"],
    ["  * tief¦", "  tief¦"],
  ]);
});

test("Link aus Text, Adresse oder leer", () => {
  check("link", [
    ["«Text»", "[Text](«https://»)"],
    ["«https://example.com/a»", "[¦](https://example.com/a)"],
    ["¦", "[¦](https://)"],
  ]);
});

test("Tabelle steht immer mit Leerzeilen", () => {
  const table = "| «Spalte 1» | Spalte 2 |\n| --- | --- |\n|  |  |";
  check("table", [
    ["¦", `${table}\n`],
    ["Te¦xt", `Text\n\n${table}\n`],
    ["Te¦xt\nmehr", `Text\n\n${table}\n\n\nmehr`],
    ["Text\n\n¦", `Text\n\n${table}\n`],
  ]);
});
