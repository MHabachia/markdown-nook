import MarkdownIt from "./vendor/markdown-it.mjs";

/** Fassung in `vendor/`, die selbst keine Version ausgibt. */
export const MARKDOWN_IT_VERSION = "15.2.0";

const EXTERNAL_LINK = /^(https?|mailto):/i;
const EMBEDDED_IMAGE = /^data:/i;
// Adressen mit Schema (auch "C:") und absolute Pfade liegen nicht im Dokumentordner.
const NOT_RELATIVE = /^([a-z][a-z0-9+.-]*:|[\\/])/i;

/**
 * Liefert eine Funktion, die Markdown in sicheres HTML umwandelt.
 * `toImageUrl` macht aus einem relativen Bildpfad eine ladbare Adresse,
 * `describeBlockedImage` liefert den Ersatztext für ein gesperrtes Bild.
 */
export function createRenderer(toImageUrl, describeBlockedImage) {
  // `html: false` ist sicherheitsrelevant: HTML aus Dateien erscheint nur als Text.
  const markdown = new MarkdownIt({ html: false, linkify: true });
  // Sonst würden Dateinamen wie "notiz.md" als Internetadresse erkannt.
  markdown.linkify.set({ fuzzyLink: false, fuzzyEmail: false });

  markdown.core.ruler.push("adapt_to_app", ({ tokens }) => {
    for (const token of tokens) {
      if (token.type === "th_open" || token.type === "td_open") adaptAlignment(token);
      for (const child of token.children ?? []) {
        if (child.type === "link_open") adaptLink(child);
        if (child.type === "image") adaptImage(child, toImageUrl);
      }
    }
  });
  markdown.renderer.rules.blocked_image = (tokens, index) => {
    const { content, meta } = tokens[index];
    const { escapeHtml } = markdown.utils;
    const text = describeBlockedImage(content || meta.source);
    return `<span class="blocked-image" title="${escapeHtml(meta.source)}">[${escapeHtml(text)}]</span>`;
  };

  return (text) => markdown.render(text);
}

// Die Content Security Policy verbietet style-Attribute, deshalb Klassen.
function adaptAlignment(token) {
  const alignment = token.attrGet("style")?.match(/^text-align:\s*(left|center|right)$/)?.[1];
  if (!alignment) return;
  removeAttribute(token, "style");
  token.attrSet("class", `align-${alignment}`);
}

// Relative Links würden die Oberfläche selbst verlassen und bleiben daher ohne Ziel.
function adaptLink(token) {
  const target = token.attrGet("href") ?? "";
  if (EXTERNAL_LINK.test(target)) return;
  removeAttribute(token, "href");
  token.attrSet("title", target);
}

function adaptImage(token, toImageUrl) {
  const source = token.attrGet("src") ?? "";
  if (EMBEDDED_IMAGE.test(source)) return;
  if (source === "" || NOT_RELATIVE.test(source)) {
    token.type = "blocked_image";
    token.meta = { source };
    return;
  }
  token.attrSet("src", toImageUrl(decodePath(source.replace(/[?#].*$/, ""))));
}

function decodePath(path) {
  try {
    return decodeURIComponent(path);
  } catch {
    // Kein gültig kodierter Pfad, also ist der Text selbst der Dateiname.
    return path;
  }
}

function removeAttribute(token, name) {
  token.attrs = token.attrs.filter(([key]) => key !== name);
}
