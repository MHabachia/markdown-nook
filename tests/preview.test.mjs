import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import { createRenderer, MARKDOWN_IT_VERSION } from "../src/preview.js";

const render = createRenderer(
  (path) => `bild:${path}`,
  (name) => `gesperrt: ${name}`,
);

test("nennt die Version der mitgelieferten markdown-it-Datei", async () => {
  const file = new URL("../src/vendor/markdown-it.mjs", import.meta.url);
  const [, version] = (await readFile(file, "utf8")).match(/^\/\*! markdown-it (\S+)/);
  assert.equal(MARKDOWN_IT_VERSION, version);
});

test("stellt übliche Elemente dar", () => {
  const html = render("# Titel\n\n**fett** und `code`\n\n- a\n- b\n\n```js\nx < 1\n```\n");
  assert.match(html, /<h1>Titel<\/h1>/);
  assert.match(html, /<strong>fett<\/strong> und <code>code<\/code>/);
  assert.match(html, /<li>a<\/li>/);
  assert.match(html, /<pre><code class="language-js">x &lt; 1\n<\/code><\/pre>/);
});

test("richtet Tabellenspalten über Klassen statt style aus", () => {
  const html = render("| a | b | c |\n|:--|:-:|--:|\n| 1 | 2 | 3 |\n");
  for (const alignment of ["left", "center", "right"]) {
    assert.match(html, new RegExp(`<td class="align-${alignment}">`));
  }
  assert.doesNotMatch(html, /style=/);
});

test("führt eingebettetes HTML nicht aus", () => {
  const html = render('<script>alert(1)</script>\n\nText <img src=x onerror="alert(1)">\n');
  assert.doesNotMatch(html, /<script|<img/);
  assert.match(html, /&lt;script&gt;/);
});

test("maskiert Sonderzeichen in Attributen", () => {
  const html = render('![a"b<c](https://example.com/"onerror="x)\n\n![x"y](a.png "t\\"u")\n');
  assert.doesNotMatch(html, /"onerror="/);
  assert.match(html, /alt="x&quot;y"/);
});

test("behält nur Web- und Mail-Links", () => {
  assert.match(render("[a](https://example.com)"), /<a href="https:\/\/example.com">/);
  assert.match(render("[a](mailto:a@example.com)"), /<a href="mailto:/);
  assert.match(render("https://example.com/x"), /<a href="https:\/\/example.com\/x">/);
  for (const target of ["andere.md", "/", "#kapitel", "//example.com", "ftp://example.com"]) {
    assert.doesNotMatch(render(`[a](${target})`), /href=/, target);
  }
  assert.doesNotMatch(render("[a](javascript:alert(1))"), /<a/);
});

test("macht aus Dateinamen keine Links", () => {
  assert.doesNotMatch(render("Siehe notiz.md"), /<a/);
});

test("übergibt relative Bildpfade dekodiert und ohne Zusätze", () => {
  assert.match(render("![x](bilder/a.png)"), /src="bild:bilder\/a.png"/);
  assert.match(render("![x](<mein bild ä.png>)"), /src="bild:mein bild ä.png"/);
  assert.match(render("![x](a.png?raw=true#b)"), /src="bild:a.png"/);
  assert.match(render("![x](100%.png)"), /src="bild:100%.png"/);
});

test("lädt keine Bilder aus dem Netz oder über absolute Pfade", () => {
  for (const source of ["https://example.com/a.png", "//example.com/a.png", "/etc/a.png", "C:/a.png"]) {
    const html = render(`![Foto](${source})`);
    assert.doesNotMatch(html, /<img/, source);
    assert.match(html, /\[gesperrt: Foto\]/, source);
  }
});
