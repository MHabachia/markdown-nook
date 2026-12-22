/**
 * Erzeugt `latest.json`, in der die App nach Updates sucht.
 * Aufruf: node scripts/update-manifest.mjs <Paketordner> <Tag> <Besitzer/Repository>
 */
import { readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const PACKAGES = {
  "darwin-aarch64": ".app.tar.gz",
  "windows-x86_64": "-setup.exe",
};

/** `signatures` ordnet jedem Paketnamen den Inhalt seiner `.sig`-Datei zu. */
export function createManifest({ signatures, publicKey, tag, repository }) {
  const platforms = {};
  for (const [platform, ending] of Object.entries(PACKAGES)) {
    const names = Object.keys(signatures).filter((name) => name.endsWith(ending));
    if (names.length !== 1) {
      throw new Error(`${platform}: genau ein signiertes Paket erwartet, gefunden: ${names.length}`);
    }
    const [name] = names;
    // Sonst würden installierte Apps das Update erst nach dem Download ablehnen.
    if (keyId(signatures[name]) !== keyId(publicKey)) {
      throw new Error(`${name} ist nicht mit dem Schlüssel aus tauri.conf.json signiert`);
    }
    platforms[platform] = {
      signature: signatures[name],
      url: `https://github.com/${repository}/releases/download/${tag}/${name}`,
    };
  }
  return { version: tag.replace(/^v/, ""), platforms };
}

/** Kennung des Schlüssels: Bytes 2 bis 9 der zweiten Zeile, bei Schlüssel und Signatur gleich. */
function keyId(encoded) {
  const line = Buffer.from(encoded, "base64").toString("utf8").split("\n")[1] ?? "";
  const id = Buffer.from(line, "base64").subarray(2, 10);
  if (id.length !== 8) throw new Error("Schlüssel oder Signatur fehlt oder ist beschädigt");
  return id.toString("hex");
}

async function main([folder, tag, repository]) {
  const signatures = {};
  for (const file of await readdir(folder)) {
    if (!file.endsWith(".sig")) continue;
    signatures[file.slice(0, -".sig".length)] = (await readFile(join(folder, file), "utf8")).trim();
  }
  const config = new URL("../src-tauri/tauri.conf.json", import.meta.url);
  const publicKey = JSON.parse(await readFile(config, "utf8")).plugins.updater.pubkey;
  const manifest = createManifest({ signatures, publicKey, tag, repository });
  await writeFile(join(folder, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) await main(process.argv.slice(2));
