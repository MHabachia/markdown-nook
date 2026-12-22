/**
 * Stellt den mitgelieferten Konverter zusammen: Python und MarkItDown mit allen Bibliotheken,
 * in festen Versionen und mit geprüften Prüfsummen, dazu das Skript für den Aufruf.
 * Ergebnis: `src-tauri/converter/`.
 * Aufruf: node scripts/converter/build.mjs
 */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const RELEASE = "20261215";
const VERSION = "3.13.18";
/** `keep` nennt alles, was vom obersten Ordner bleibt. `python` steht auch in `convert.rs`. */
const PLATFORMS = {
  "darwin-arm64": {
    target: "aarch64-apple-darwin",
    sha256: "d48c41b0e03bb060c3a87e18b00e4b1947671fb0286fa6c9066e1637f40c82c8",
    python: "bin/python3.13",
    library: "lib/python3.13",
    keep: { ".": /^(bin|lib)$/, bin: /^python3\.13$/, lib: /^python3\.13$/ },
  },
  "win32-x64": {
    target: "x86_64-pc-windows-msvc",
    sha256: "8eeb270d51cc9cd544cb6c314719f170b251859b61016ec7915494d016ef5932",
    python: "python.exe",
    library: "Lib",
    keep: { ".": /^(python\.exe|python3\d*\.dll|vcruntime.*\.dll|DLLs|Lib|LICENSE\.txt)$/i, DLLs: /^(?!_tkinter|tcl|tk)/i },
  },
};
/** Teile von Python, die nur für Entwicklung, Installation und Fenster gebraucht werden. */
const UNUSED = /^(ensurepip|idlelib|tkinter|turtledemo|test|config-.*|EXTERNALLY-MANAGED)$/;

const here = fileURLToPath(new URL(".", import.meta.url));
const script = fileURLToPath(new URL("../../src-tauri/python/convert.py", import.meta.url));
const folder = fileURLToPath(new URL("../../src-tauri/converter", import.meta.url));

function keepOnly(path, pattern) {
  for (const name of readdirSync(path)) {
    if (!pattern.test(name)) rmSync(join(path, name), { recursive: true });
  }
}

async function download({ target, sha256 }) {
  const name = `cpython-${VERSION}%2B${RELEASE}-${target}-install_only_stripped.tar.gz`;
  const base = "https://github.com/astral-sh/python-build-standalone/releases/download";
  const response = await fetch(`${base}/${RELEASE}/${name}`, { signal: AbortSignal.timeout(300_000) });
  if (!response.ok) throw new Error(`Python konnte nicht geladen werden: ${response.status}`);
  const archive = Buffer.from(await response.arrayBuffer());
  const actual = createHash("sha256").update(archive).digest("hex");
  if (actual !== sha256) throw new Error(`Falsche Prüfsumme für ${name}: ${actual}`);
  return archive;
}

function removeUnused(library) {
  for (const name of readdirSync(library)) {
    if (UNUSED.test(name)) rmSync(join(library, name), { recursive: true });
  }
  const packages = join(library, "site-packages");
  for (const name of readdirSync(packages)) {
    if (/^pip(-.*)?$/.test(name)) rmSync(join(packages, name), { recursive: true });
  }
  // Die Tests von numpy und pandas sind groß und werden zur Laufzeit nicht geladen.
  for (const name of ["numpy", "pandas"]) {
    for (const entry of readdirSync(join(packages, name), { recursive: true, withFileTypes: true })) {
      const path = join(entry.parentPath, entry.name);
      if (entry.isDirectory() && entry.name === "tests") rmSync(path, { recursive: true, force: true });
    }
  }
}

async function build() {
  const platform = PLATFORMS[`${process.platform}-${process.arch}`];
  if (!platform) throw new Error(`Kein Konverter für ${process.platform}-${process.arch}`);
  const archive = await download(platform);

  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder);
  // Über die Standardeingabe, weil manche tar-Programme "C:" im Pfad für einen Rechnernamen halten.
  execFileSync("tar", ["-xzf", "-", "--strip-components=1"], { cwd: folder, input: archive });

  const run = (...args) =>
    execFileSync(join(folder, platform.python), ["-I", "-B", ...args], { stdio: "inherit" });
  run(
    ...["-m", "pip", "--isolated", "--disable-pip-version-check", "install", "--quiet", "--no-compile"],
    ...["--no-deps", "--only-binary=:all:", "--require-hashes", "--break-system-packages"],
    ...["--requirement", join(here, "requirements.txt")],
  );

  const library = join(folder, platform.library);
  removeUnused(library);
  for (const [path, pattern] of Object.entries(platform.keep)) keepOnly(join(folder, path), pattern);
  cpSync(script, join(folder, "convert.py"));
  cpSync(join(here, "licenses"), join(folder, "licenses"), { recursive: true });
  // Vorübersetzt startet Python schneller. Ohne Zeitstempel gilt das auch nach dem Kopieren.
  run("-m", "compileall", "-q", "-j", "0", "-s", folder, "--invalidation-mode", "unchecked-hash", library);
}

try {
  await build();
} catch (error) {
  // Ein halber Konverter könnte sonst unbemerkt ins Paket gelangen.
  if (existsSync(folder)) rmSync(folder, { recursive: true, force: true });
  throw error;
}
