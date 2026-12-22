import assert from "node:assert/strict";
import { test } from "node:test";

import { createManifest } from "../scripts/update-manifest.mjs";

/** Aufbau wie bei minisign: Kommentar, dann Kennung des Verfahrens (2 Bytes) und des Schlüssels (8 Bytes). */
function encoded(id, kind = "ED") {
  const line = Buffer.from(kind + id + "Rest").toString("base64");
  return Buffer.from(`untrusted comment: Test\n${line}\n`).toString("base64");
}

const mac = "Markdown.Nook.app.tar.gz";
const windows = "Markdown.Nook_1.1.0_x64-setup.exe";
const input = {
  signatures: { [mac]: encoded("SCHLUES1"), [windows]: encoded("SCHLUES1") },
  publicKey: encoded("SCHLUES1", "Ed"),
  tag: "v1.1.0",
  repository: "MHabachia/markdown-nook",
};

test("nennt Version, Adresse und Signatur je System", () => {
  const base = "https://github.com/MHabachia/markdown-nook/releases/download/v1.1.0/";
  assert.deepEqual(createManifest(input), {
    version: "1.1.0",
    platforms: {
      "darwin-aarch64": { signature: input.signatures[mac], url: base + mac },
      "windows-x86_64": { signature: input.signatures[windows], url: base + windows },
    },
  });
});

test("bricht ab, wenn ein Paket fehlt oder doppelt ist", () => {
  const signature = encoded("SCHLUES1");
  assert.throws(() => createManifest({ ...input, signatures: { [mac]: signature } }), /windows-x86_64/);
  const doubled = { ...input.signatures, [`alt-${mac}`]: signature };
  assert.throws(() => createManifest({ ...input, signatures: doubled }), /darwin-aarch64/);
});

test("bricht ab, wenn der Schlüssel fehlt oder nicht passt", () => {
  assert.throws(() => createManifest({ ...input, publicKey: "" }), /fehlt/);
  assert.throws(() => createManifest({ ...input, publicKey: encoded("SCHLUES2", "Ed") }), /nicht mit dem Schlüssel/);
});
