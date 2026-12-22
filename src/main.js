import { formats } from "./format.js";
import { resolveLanguage, textsFor, translate } from "./i18n.js";
import { createRenderer, MARKDOWN_IT_VERSION } from "./preview.js";
import {
  DEFAULT_SETTINGS,
  FONT_SIZE,
  limitFontSize,
  loadSettings,
  saveSettings,
} from "./settings.js";
import { countWords } from "./words.js";

const { Channel, convertFileSrc, invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getVersion } = window.__TAURI__.app;

const editor = document.querySelector("#editor");
const message = document.querySelector("#message");
const preview = document.querySelector("#preview");
const toolbar = document.querySelector("#toolbar");
const settingsDialog = document.querySelector("#settings");
const fontSizeOutput = document.querySelector("#font-size");
const fileName = document.querySelector("#file-name");
const fileState = document.querySelector("#file-state");
const wordCount = document.querySelector("#word-count");
const importStatus = document.querySelector("#import-status");
const converterStatus = document.querySelector("#converter-status");
const updateStatus = document.querySelector("#update-status");
const updateSearch = document.querySelector("#update-search");
const updateInstall = document.querySelector("#update-install");
const updateNotice = document.querySelector("#update-notice");

const UPDATE_DELAY_MS = 150;
const imageBaseUrl = convertFileSrc("", "document-image");
const render = createRenderer(
  (path) => `${imageBaseUrl}?path=${encodeURIComponent(path)}&v=${imageVersion}`,
  (name) => texts.blockedImage(name),
);

let savedText = "";
let unsaved = false;
// Bis zum Ende des Starts gesperrt, sonst könnte "Neu" eine gerade geöffnete Datei verwerfen.
let busy = true;
let importing = false;
let quitAfterImport = false;
let openAfterwards = false;
/** `state` ist idle, checking, current, available, installing oder failed. */
let update = { state: "idle" };
// Fehlt, bis die erste Prüfung von MarkItDown fertig ist.
let converter;
let updateTimer;
// Ändert die Bildadressen, damit nach Öffnen oder Speichern keine alten Bilder erscheinen.
let imageVersion = 0;
let settings = loadSettings(localStorage);
let view = settings.startView;
let language;
let texts;

const actions = {
  new: async () => {
    if (!(await mayDiscardText())) return;
    await invoke("new_document");
    await showText("");
  },
  open: async () => {
    if (!(await mayDiscardText())) return;
    const text = await invoke("open_document");
    if (text !== null) await showText(text);
  },
  "open-requested": async () => {
    settingsDialog.close();
    if (!(await mayDiscardText())) return;
    const text = await invoke("open_requested");
    if (text !== null) await showText(text);
  },
  import: async () => {
    if (!(await mayDiscardText())) return;
    if (!(await invoke("choose_import"))) return;
    showImporting(true);
    try {
      const text = await invoke("convert_import");
      if (text !== null) await showText(text, false);
    } finally {
      showImporting(false);
    }
  },
  save: () => save(false),
  "save-as": () => save(true),
  quit: async () => {
    if (await mayDiscardText()) await invoke("quit");
  },
  "toggle-preview": async () => showView(view === "text" ? "both" : "text"),
  settings: async () => {
    if (settingsDialog.open) return;
    settingsDialog.showModal();
    // Läuft nebenher, damit das Fenster sofort bedienbar ist.
    checkConverter().catch(showError);
  },
  update: async () => {
    if (!(await mayDiscardText())) return;
    await installUpdate();
  },
};

async function save(choosePath) {
  const text = editor.value;
  if (!(await invoke("save_document", { text, choosePath }))) return false;
  savedText = text;
  refreshImages();
  await updateUnsaved();
  return true;
}

async function mayDiscardText() {
  if (editor.value === savedText) return true;
  const choice = await invoke("ask_about_unsaved_changes");
  if (choice === "save") return save(false);
  return choice === "discard";
}

async function showText(text, isSaved = true) {
  editor.value = text;
  editor.setSelectionRange(0, 0);
  editor.scrollTop = 0;
  editor.focus();
  savedText = isSaved ? editor.value : "";
  preview.scrollTop = 0;
  refreshImages();
  await updateUnsaved();
}

async function updateUnsaved() {
  unsaved = editor.value !== savedText;
  showStatus(await invoke("set_unsaved", { unsaved }));
}

function showStatus({ name, isNew }) {
  fileName.textContent = name;
  if (unsaved) fileState.textContent = texts.stateUnsaved;
  else fileState.textContent = isNew ? texts.stateNew : texts.stateSaved;
}

function refreshImages() {
  imageVersion += 1;
  showDerivedContent();
}

/** Aktualisiert alles, was sich aus dem Text ergibt. */
function showDerivedContent() {
  clearTimeout(updateTimer);
  wordCount.textContent = texts.wordCount(countWords(editor.value));
  if (view !== "text") preview.innerHTML = render(editor.value);
}

function showView(next) {
  view = next;
  editor.hidden = view === "preview";
  preview.hidden = view === "text";
  markPressed("[data-view]", (button) => button.dataset.view === view);
  updateFormatButtons();
  showDerivedContent();
  if (!editor.hidden) editor.focus();
}

function updateFormatButtons() {
  // Ohne sichtbaren Text wäre nicht zu erkennen, was formatiert wird.
  const disabled = editor.hidden || editor.readOnly;
  for (const button of toolbar.querySelectorAll("[data-format]")) button.disabled = disabled;
}

/** Sperrt den Text während der Umwandlung, weil das Ergebnis ihn ersetzt. */
function showImporting(active) {
  importing = active;
  importStatus.hidden = !active;
  lockText(active);
  if (!active) editor.focus();
}

function lockText(locked) {
  editor.readOnly = locked;
  updateFormatButtons();
}

function applyFormat(name) {
  const { value, selectionStart, selectionEnd } = editor;
  const edit = formats[name](value, selectionStart, selectionEnd, texts.tableColumn);
  editor.focus();
  editor.setSelectionRange(edit.from, edit.to);
  // Veraltet, aber der einzige Weg, bei dem Widerrufen in einem Textfeld weiter funktioniert.
  const command = edit.insert === "" ? "delete" : "insertText";
  if (!document.execCommand(command, false, edit.insert)) {
    editor.setRangeText(edit.insert);
    editor.dispatchEvent(new Event("input"));
  }
  editor.setSelectionRange(edit.selectFrom, edit.selectTo);
}

async function changeSettings(changes) {
  settings = { ...settings, ...changes };
  try {
    await showSettings();
    saveSettings(localStorage, settings);
  } catch (error) {
    showError(texts.settingsFailed(error.message ?? error));
  }
}

async function showSettings() {
  document.documentElement.dataset.theme = settings.theme;
  document.documentElement.style.setProperty("--font-size", `${settings.fontSize}px`);
  fontSizeOutput.textContent = settings.fontSize;
  markPressed("[data-setting]", ({ dataset }) => dataset.value === settings[dataset.setting]);
  for (const button of settingsDialog.querySelectorAll("[data-font-step]")) {
    const limit = button.dataset.fontStep > 0 ? FONT_SIZE.max : FONT_SIZE.min;
    button.disabled = settings.fontSize === limit;
  }
  await showLanguage();
}

async function showLanguage() {
  const next = resolveLanguage(settings.language, navigator.language);
  if (next === language) return;
  language = next;
  texts = textsFor(language);
  document.documentElement.lang = language;
  translate(document, texts);
  showConverter();
  showUpdate(update);
  showDerivedContent();
  showStatus(await invoke("set_language", { language }));
}

async function checkConverter() {
  converter = await invoke("converter_status");
  showConverter();
}

function showConverter() {
  converterStatus.textContent = describeConverter();
}

function describeConverter() {
  if (!converter) return texts.converterChecking;
  if (converter.state === "ready") return texts.converterReady(converter.version);
  return converter.state === "missing" ? texts.converterMissing : texts.converterBroken;
}

async function checkForUpdate() {
  if (["checking", "installing"].includes(update.state)) return;
  showUpdate({ state: "checking" });
  try {
    const version = await invoke("check_for_update");
    showUpdate(version === null ? { state: "current" } : { state: "available", version });
  } catch (error) {
    showUpdate({ state: "failed", error });
  }
}

/** Kehrt nur bei einem Fehler zurück, sonst startet die App neu. */
async function installUpdate() {
  const onProgress = new Channel();
  onProgress.onmessage = (percent) => {
    if (update.state === "installing") showUpdate({ state: "installing", percent });
  };
  showUpdate({ state: "installing", percent: 0 });
  // Nach der Rückfrage getippter Text ginge beim Neustart verloren.
  lockText(true);
  try {
    await invoke("install_update", { onProgress });
  } catch (error) {
    lockText(false);
    showUpdate({ state: "failed", error });
  }
}

function showUpdate(next) {
  update = next;
  const { state } = update;
  updateStatus.textContent = describeUpdate();
  updateSearch.hidden = ["available", "installing"].includes(state);
  updateSearch.disabled = state === "checking";
  updateInstall.hidden = state !== "available";
  // Fehler stehen nur in den Einstellungen, damit die App ohne Internet nicht stört.
  updateNotice.hidden = !["available", "installing"].includes(state);
  updateNotice.textContent = updateStatus.textContent;
}

function describeUpdate() {
  switch (update.state) {
    case "checking":
      return texts.updateChecking;
    case "current":
      return texts.updateCurrent;
    case "available":
      return texts.updateAvailable(update.version);
    case "installing":
      return texts.updateInstalling(update.percent);
    case "failed":
      return describeUpdateError(update.error);
    default:
      return texts.updateIdle;
  }
}

function describeUpdateError(error) {
  switch (error) {
    case "notChecked":
      return texts.updateNotChecked;
    case "noneOffered":
      return texts.updateNoneOffered;
    case "notDownloaded":
      return texts.updateNotDownloaded;
    case "notTrusted":
      return texts.updateNotTrusted;
    case "wrongFolder":
      return texts.updateWrongFolder;
    case "notInstalled":
      return texts.updateNotInstalled;
    default:
      return String(error);
  }
}

async function showTechVersions() {
  const { tauri, webview, rust } = await invoke("tech_versions");
  document.querySelector("#tauri-version").textContent = tauri;
  document.querySelector("#webview-version").textContent = webview ?? "–";
  document.querySelector("#markdown-it-version").textContent = MARKDOWN_IT_VERSION;
  document.querySelector("#rust-version").textContent = rust;
}

function markPressed(selector, isPressed) {
  for (const button of document.querySelectorAll(selector)) {
    button.setAttribute("aria-pressed", isPressed(button));
  }
}

function showError(error) {
  message.textContent = String(error);
  message.hidden = false;
}

async function run(action) {
  // Verhindert, dass zwei Dialoge gleichzeitig offen sind.
  if (busy) {
    // Die Datei wurde außerhalb der App gewählt, der Wunsch darf nicht verloren gehen.
    if (action === "open-requested") openAfterwards = true;
    if (importing && action === "quit") {
      quitAfterImport = true;
      cancelImport();
    }
    // Vor dem Update wurde schon nach ungespeichertem Text gefragt.
    if (update.state === "installing" && action === "quit") {
      invoke("quit").catch(showError);
    }
    return;
  }
  busy = true;
  message.hidden = true;
  try {
    await actions[action]();
  } catch (error) {
    showError(error);
  } finally {
    busy = false;
  }
  if (quitAfterImport) {
    quitAfterImport = false;
    await run("quit");
  }
  if (openAfterwards) {
    openAfterwards = false;
    await run("open-requested");
  }
}

function cancelImport() {
  invoke("cancel_import").catch(showError);
}

editor.addEventListener("input", () => {
  if ((editor.value !== savedText) !== unsaved) updateUnsaved().catch(showError);
  clearTimeout(updateTimer);
  updateTimer = setTimeout(showDerivedContent, UPDATE_DELAY_MS);
});

toolbar.addEventListener("click", ({ target }) => {
  const button = target.closest("button");
  if (!button) return;
  const { action, format, view: nextView } = button.dataset;
  if (action) run(action);
  if (format) applyFormat(format);
  if (nextView) showView(nextView);
});

settingsDialog.addEventListener("click", ({ target }) => {
  const { setting, value, fontStep } = target.closest("button")?.dataset ?? {};
  if (setting) changeSettings({ [setting]: value });
  if (fontStep) changeSettings({ fontSize: limitFontSize(settings.fontSize + Number(fontStep)) });
});
document
  .querySelector("#settings-reset")
  .addEventListener("click", () => changeSettings(DEFAULT_SETTINGS));
document.querySelector("#settings-close").addEventListener("click", () => settingsDialog.close());

document.querySelector("#import-cancel").addEventListener("click", cancelImport);

updateSearch.addEventListener("click", checkForUpdate);
updateInstall.addEventListener("click", () => run("update"));
updateNotice.addEventListener("click", () => run("settings"));

listen("action", ({ payload }) => run(payload)).catch(showError);
getVersion()
  .then((version) => (document.querySelector("#version").textContent = `Markdown Nook ${version}`))
  .catch(showError);
showTechVersions().catch(showError);

await showSettings().catch(showError);
showView(view);
// Nach einem Neuladen der Seite darf keine früher geöffnete Datei überschrieben werden.
busy = false;
await run("new");
// Die App wurde vielleicht mit einer Datei gestartet.
await run("open-requested");
if (settings.updateCheck === "on") checkForUpdate();
