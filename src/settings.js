const STORAGE_KEY = "settings";
const CHOICES = {
  language: ["system", "de", "en"],
  theme: ["system", "light", "dark"],
  startView: ["text", "both", "preview"],
  updateCheck: ["on", "off"],
};
export const FONT_SIZE = { min: 11, max: 24 };
export const DEFAULT_SETTINGS = {
  language: "system",
  theme: "system",
  startView: "both",
  updateCheck: "on",
  fontSize: 15,
};

export function loadSettings(storage) {
  let stored;
  try {
    stored = JSON.parse(storage.getItem(STORAGE_KEY));
  } catch {
    // Beschädigte Einstellungen sind unkritisch, dann gelten die Standardwerte.
    stored = null;
  }
  const settings = { ...DEFAULT_SETTINGS, fontSize: limitFontSize(stored?.fontSize) };
  for (const [name, choices] of Object.entries(CHOICES)) {
    if (choices.includes(stored?.[name])) settings[name] = stored[name];
  }
  return settings;
}

export function saveSettings(storage, settings) {
  storage.setItem(STORAGE_KEY, JSON.stringify(settings));
}

export function limitFontSize(size) {
  if (!Number.isInteger(size)) return DEFAULT_SETTINGS.fontSize;
  return Math.min(FONT_SIZE.max, Math.max(FONT_SIZE.min, size));
}
