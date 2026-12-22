/** Texte der Oberfläche. Menü und Dialoge stehen in `src-tauri/src/texts.rs`. */
const TEXTS = {
  de: {
    fileGroup: "Datei",
    new: "Neu",
    open: "Öffnen",
    import: "Importieren",
    importing: "Wird umgewandelt …",
    cancel: "Abbrechen",
    save: "Speichern",
    formatGroup: "Formatierung",
    heading: "Überschrift",
    bold: "Fett",
    italic: "Kursiv",
    list: "Liste",
    link: "Link",
    code: "Code",
    table: "Tabelle",
    tableColumn: "Spalte",
    view: "Ansicht",
    viewText: "Text",
    viewBoth: "Beides",
    viewPreview: "Vorschau",
    editorLabel: "Markdown-Text",
    editorPlaceholder: "Markdown schreiben …",
    previewPlaceholder: "Hier erscheint die Vorschau, sobald du schreibst.",
    stateNew: "Neu",
    stateSaved: "Gespeichert",
    stateUnsaved: "Nicht gespeichert",
    settings: "Einstellungen",
    language: "Sprache",
    system: "System",
    theme: "Darstellung",
    themeLight: "Hell",
    themeDark: "Dunkel",
    fontSize: "Schriftgröße",
    smaller: "Kleiner",
    larger: "Größer",
    startView: "Ansicht beim Start",
    updateCheck: "Beim Start nach Updates suchen",
    on: "An",
    off: "Aus",
    updateSearch: "Jetzt suchen",
    updateInstall: "Installieren und neu starten",
    updateIdle: "Noch nicht nach Updates gesucht",
    updateChecking: "Suche nach Updates …",
    updateCurrent: "Die App ist aktuell",
    updateAvailable: (version) => `Version ${version} ist verfügbar`,
    updateInstalling: (percent) => `Update wird geladen … ${percent} %`,
    updateNotChecked: "Suche nicht möglich. Besteht eine Internetverbindung?",
    updateNoneOffered: "Zurzeit wird kein Update angeboten",
    updateNotDownloaded: "Das Update konnte nicht geladen werden.",
    updateNotTrusted: "Das Update ist nicht gültig signiert und wurde nicht installiert.",
    updateWrongFolder:
      "Das Update konnte nicht installiert werden. Liegt die App im Ordner „Programme“?",
    updateNotInstalled: "Das Update konnte nicht installiert werden.",
    tech: "Technik",
    converterChecking: "wird geprüft …",
    converterReady: (version) => `${version} · Import bereit`,
    converterMissing: "fehlt · kein Import möglich",
    converterBroken: "startet nicht · kein Import möglich",
    reset: "Zurücksetzen",
    done: "Fertig",
    wordCount: (count) => `${count.toLocaleString("de-DE")} ${count === 1 ? "Wort" : "Wörter"}`,
    blockedImage: (name) => `Bild nicht geladen: ${name}`,
    settingsFailed: (reason) => `Die Einstellung konnte nicht übernommen werden: ${reason}`,
  },
  en: {
    fileGroup: "File",
    new: "New",
    open: "Open",
    import: "Import",
    importing: "Converting…",
    cancel: "Cancel",
    save: "Save",
    formatGroup: "Formatting",
    heading: "Heading",
    bold: "Bold",
    italic: "Italic",
    list: "List",
    link: "Link",
    code: "Code",
    table: "Table",
    tableColumn: "Column",
    view: "View",
    viewText: "Text",
    viewBoth: "Both",
    viewPreview: "Preview",
    editorLabel: "Markdown text",
    editorPlaceholder: "Write Markdown…",
    previewPlaceholder: "The preview appears here as you write.",
    stateNew: "New",
    stateSaved: "Saved",
    stateUnsaved: "Not saved",
    settings: "Settings",
    language: "Language",
    system: "System",
    theme: "Appearance",
    themeLight: "Light",
    themeDark: "Dark",
    fontSize: "Font size",
    smaller: "Smaller",
    larger: "Larger",
    startView: "View at startup",
    updateCheck: "Check for updates at startup",
    on: "On",
    off: "Off",
    updateSearch: "Check now",
    updateInstall: "Install and restart",
    updateIdle: "Not checked for updates yet",
    updateChecking: "Checking for updates…",
    updateCurrent: "The app is up to date",
    updateAvailable: (version) => `Version ${version} is available`,
    updateInstalling: (percent) => `Downloading update… ${percent}%`,
    updateNotChecked: "Could not check for updates. Are you online?",
    updateNoneOffered: "No update is offered at the moment",
    updateNotDownloaded: "The update could not be downloaded.",
    updateNotTrusted: "The update is not validly signed and was not installed.",
    updateWrongFolder: "The update could not be installed. Is the app in the Applications folder?",
    updateNotInstalled: "The update could not be installed.",
    tech: "Technology",
    converterChecking: "checking…",
    converterReady: (version) => `${version} · import ready`,
    converterMissing: "missing · import unavailable",
    converterBroken: "does not start · import unavailable",
    reset: "Reset",
    done: "Done",
    wordCount: (count) => `${count.toLocaleString("en-US")} ${count === 1 ? "word" : "words"}`,
    blockedImage: (name) => `Image not loaded: ${name}`,
    settingsFailed: (reason) => `The setting could not be applied: ${reason}`,
  },
};

export function textsFor(language) {
  return TEXTS[language];
}

/** Macht aus der Einstellung eine Sprache; "system" folgt dem Betriebssystem. */
export function resolveLanguage(choice, systemLanguage) {
  if (choice !== "system") return choice;
  return /^de\b/i.test(systemLanguage) ? "de" : "en";
}

/** Füllt alle Elemente mit `data-text`, `data-label` oder `data-hint`. */
export function translate(root, texts) {
  for (const element of root.querySelectorAll("[data-text]")) {
    element.textContent = texts[element.dataset.text];
  }
  for (const element of root.querySelectorAll("[data-label]")) {
    const label = texts[element.dataset.label];
    element.setAttribute("aria-label", label);
    if (element.matches("button")) element.title = label;
  }
  for (const element of root.querySelectorAll("[data-hint]")) {
    element.setAttribute("placeholder", texts[element.dataset.hint]);
  }
}
