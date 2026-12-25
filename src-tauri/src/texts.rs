//! Sichtbare Texte für Menü, Dialoge und Fehlermeldungen.
//! Die Texte der Oberfläche stehen in `src/i18n.js`.

use serde::Deserialize;

/// Bis die Oberfläche ihre Sprache meldet, gilt Englisch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    De,
    #[default]
    En,
}

impl Language {
    pub fn texts(self) -> &'static Texts {
        match self {
            Self::De => &GERMAN,
            Self::En => &ENGLISH,
        }
    }
}

pub struct Texts {
    pub untitled: &'static str,

    pub file: &'static str,
    pub new: &'static str,
    pub open: &'static str,
    pub import: &'static str,
    pub save: &'static str,
    pub save_as: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub edit: &'static str,
    pub cut: &'static str,
    pub copy: &'static str,
    pub paste: &'static str,
    pub select_all: &'static str,
    pub view: &'static str,
    pub toggle_preview: &'static str,
    #[cfg(target_os = "macos")]
    pub hide: &'static str,
    #[cfg(target_os = "macos")]
    pub undo: &'static str,
    #[cfg(target_os = "macos")]
    pub redo: &'static str,

    pub unsaved_title: &'static str,
    /// Steht vor und nach dem Dateinamen.
    pub unsaved_question: (&'static str, &'static str),
    pub discard: &'static str,
    pub cancel: &'static str,

    pub changed_title: &'static str,
    /// Steht vor und nach dem Dateinamen.
    pub changed_question: (&'static str, &'static str),
    pub overwrite: &'static str,
    pub missing_title: &'static str,
    /// Steht vor und nach dem Dateinamen.
    pub missing_question: (&'static str, &'static str),
    pub create_again: &'static str,

    pub not_opened: &'static str,
    pub not_saved: &'static str,
    pub not_utf8: &'static str,
    /// Nennt die Grenze aus `document::MAX_SIZE`.
    pub file_too_large: &'static str,
    pub not_found: &'static str,
    pub permission_denied: &'static str,

    pub documents: &'static str,
    pub not_imported: &'static str,
    pub converter_missing: &'static str,
    pub converter_not_started: &'static str,
    pub conversion_failed: &'static str,
    pub unsupported: &'static str,
    /// Nennt die Grenze aus `convert::LIMITS`.
    pub import_too_large: &'static str,
    pub needs_too_much_memory: &'static str,
    pub timeout: &'static str,
    pub too_large: &'static str,
    pub no_text: &'static str,
}

const GERMAN: Texts = Texts {
    untitled: "Unbenannt.md",

    file: "Datei",
    new: "Neu",
    open: "Öffnen …",
    import: "Importieren …",
    save: "Speichern",
    save_as: "Speichern unter …",
    settings: "Einstellungen …",
    quit: "Beenden",
    edit: "Bearbeiten",
    cut: "Ausschneiden",
    copy: "Kopieren",
    paste: "Einfügen",
    select_all: "Alles auswählen",
    view: "Ansicht",
    toggle_preview: "Vorschau ein-/ausblenden",
    #[cfg(target_os = "macos")]
    hide: "Ausblenden",
    #[cfg(target_os = "macos")]
    undo: "Widerrufen",
    #[cfg(target_os = "macos")]
    redo: "Wiederholen",

    unsaved_title: "Ungespeicherte Änderungen",
    unsaved_question: ("Möchtest du die Änderungen an „", "“ speichern?"),
    discard: "Nicht speichern",
    cancel: "Abbrechen",

    changed_title: "Datei wurde geändert",
    changed_question: (
        "Ein anderes Programm hat „",
        "“ geändert. Beim Überschreiben gehen diese Änderungen verloren.",
    ),
    overwrite: "Überschreiben",
    missing_title: "Datei nicht gefunden",
    missing_question: (
        "„",
        "“ gibt es am bisherigen Ort nicht mehr. Die Datei wurde gelöscht, umbenannt oder verschoben.",
    ),
    create_again: "Neu anlegen",

    not_opened: "Die Datei konnte nicht geöffnet werden:",
    not_saved: "Die Datei konnte nicht gespeichert werden:",
    not_utf8: "Sie ist kein UTF-8-Text.",
    file_too_large: "Sie ist größer als 20 MB.",
    not_found: "Datei oder Ordner wurde nicht gefunden.",
    permission_denied: "Die Berechtigung fehlt.",

    documents: "Dokumente",
    not_imported: "Die Datei konnte nicht umgewandelt werden:",
    converter_missing: "MarkItDown fehlt in der App. Installiere sie bitte neu.",
    converter_not_started: "MarkItDown konnte nicht ausgeführt werden.",
    conversion_failed:
        "MarkItDown konnte sie nicht lesen. Vielleicht ist sie beschädigt oder geschützt.",
    unsupported: "Das Format wird nicht unterstützt oder passt nicht zur Dateiendung.",
    import_too_large: "Sie ist größer als 100 MB.",
    needs_too_much_memory: "Sie braucht zu viel Arbeitsspeicher.",
    timeout: "Die Umwandlung hat zu lange gedauert.",
    too_large: "Das Ergebnis ist zu groß.",
    no_text: "Sie enthält keinen lesbaren Text. Vielleicht ist sie eingescannt.",
};

const ENGLISH: Texts = Texts {
    untitled: "Untitled.md",

    file: "File",
    new: "New",
    open: "Open…",
    import: "Import…",
    save: "Save",
    save_as: "Save As…",
    settings: "Settings…",
    quit: "Quit",
    edit: "Edit",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    view: "View",
    toggle_preview: "Show/Hide Preview",
    #[cfg(target_os = "macos")]
    hide: "Hide",
    #[cfg(target_os = "macos")]
    undo: "Undo",
    #[cfg(target_os = "macos")]
    redo: "Redo",

    unsaved_title: "Unsaved Changes",
    unsaved_question: ("Do you want to save the changes to “", "”?"),
    discard: "Don’t Save",
    cancel: "Cancel",

    changed_title: "File Has Changed",
    changed_question: (
        "Another program has changed “",
        "”. Overwriting it will discard those changes.",
    ),
    overwrite: "Overwrite",
    missing_title: "File Not Found",
    missing_question: (
        "“",
        "” is no longer in its original location. It was deleted, renamed or moved.",
    ),
    create_again: "Create Again",

    not_opened: "The file could not be opened:",
    not_saved: "The file could not be saved:",
    not_utf8: "It is not UTF-8 text.",
    file_too_large: "It is larger than 20 MB.",
    not_found: "The file or folder was not found.",
    permission_denied: "Permission denied.",

    documents: "Documents",
    not_imported: "The file could not be converted:",
    converter_missing: "MarkItDown is missing from the app. Please reinstall it.",
    converter_not_started: "MarkItDown could not be run.",
    conversion_failed: "MarkItDown could not read it. It may be damaged or protected.",
    unsupported: "The format is not supported or does not match the file extension.",
    import_too_large: "It is larger than 100 MB.",
    needs_too_much_memory: "It needs too much memory.",
    timeout: "The conversion took too long.",
    too_large: "The result is too large.",
    no_text: "It contains no readable text. It may be a scan.",
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::value::{Error, StrDeserializer};
    use serde::de::IntoDeserializer;

    #[test]
    fn accepts_only_known_languages() {
        let parse = |name: &'static str| {
            let input: StrDeserializer<'_, Error> = name.into_deserializer();
            Language::deserialize(input).ok()
        };
        assert_eq!(parse("de"), Some(Language::De));
        assert_eq!(parse("en"), Some(Language::En));
        assert_eq!(parse("fr"), None);
        assert_eq!(parse(""), None);
    }
}
