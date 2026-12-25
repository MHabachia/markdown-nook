//! Befehle für die Oberfläche. Pfade kommen nur aus dem Systemdialog oder vom
//! Betriebssystem, die Oberfläche kann keine eigenen Pfade übergeben.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use crate::convert::{self, ConvertError, Import};
use crate::document::{self, Conflict, Fingerprint, Format, Resolution};
use crate::menu;
use crate::texts::{Language, Texts};

const EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "txt"];

#[derive(Clone)]
struct OpenFile {
    path: PathBuf,
    /// Stand beim Laden oder letzten Speichern, um fremde Änderungen zu erkennen.
    fingerprint: Fingerprint,
}

#[derive(Clone, Default)]
struct OpenDocument {
    /// Fehlt, solange das Dokument nie gespeichert wurde.
    file: Option<OpenFile>,
    /// Name für ein importiertes Dokument, das noch keinen Pfad hat.
    suggested_name: Option<String>,
    format: Format,
}

impl OpenDocument {
    fn name(&self, texts: &Texts) -> String {
        self.file
            .as_ref()
            .and_then(|file| file.path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| self.suggested_name.clone())
            .unwrap_or_else(|| texts.untitled.to_string())
    }
}

#[derive(Default)]
pub struct AppState {
    document: Mutex<OpenDocument>,
    /// Vom System übergebene Datei, die noch nicht geöffnet ist.
    requested: Mutex<Option<PathBuf>>,
    unsaved: AtomicBool,
    language: Mutex<Language>,
    import: Mutex<Option<Arc<Import>>>,
}

impl AppState {
    pub fn has_unsaved_changes(&self) -> bool {
        self.unsaved.load(Ordering::SeqCst)
    }

    pub fn document_path(&self) -> Option<PathBuf> {
        self.document().file.as_ref().map(|file| file.path.clone())
    }

    pub fn request_document(&self, path: PathBuf) {
        *self.requested() = Some(path);
    }

    fn requested(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.requested
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Lädt die Datei und macht sie zum offenen Dokument. Bei einem Fehler bleibt das bisherige.
    fn load_document(&self, path: &Path) -> Result<String, String> {
        let loaded = document::load(path).map_err(|error| error.message(self.texts()))?;
        *self.document() = OpenDocument {
            file: Some(OpenFile {
                path: path.to_path_buf(),
                fingerprint: loaded.fingerprint,
            }),
            suggested_name: None,
            format: loaded.format,
        };
        Ok(loaded.text)
    }

    pub fn cancel_import(&self) {
        let import = self.import().clone();
        if let Some(import) = import {
            import.cancel();
        }
    }

    fn import(&self) -> MutexGuard<'_, Option<Arc<Import>>> {
        self.import.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn texts(&self) -> &'static Texts {
        self.language().texts()
    }

    fn language(&self) -> MutexGuard<'_, Language> {
        self.language.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn document(&self) -> MutexGuard<'_, OpenDocument> {
        // Der Inhalt wird nur als Ganzes ersetzt und ist daher immer gültig.
        self.document.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStatus {
    name: String,
    is_new: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UnsavedChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Serialize)]
pub struct TechVersions {
    tauri: &'static str,
    rust: &'static str,
    /// Fehlt, wenn das System sie nicht nennt.
    webview: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum ConverterStatus {
    Ready { version: String },
    Missing,
    Broken,
}

#[tauri::command]
pub fn tech_versions() -> TechVersions {
    TechVersions {
        tauri: tauri::VERSION,
        rust: env!("RUST_VERSION_USED"),
        webview: tauri::webview_version().ok(),
    }
}

/// Prüft, ob MarkItDown für den Import bereit ist.
#[tauri::command]
pub async fn converter_status(app: AppHandle) -> Result<ConverterStatus, String> {
    let resources = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    let version = tauri::async_runtime::spawn_blocking(move || {
        convert::version(&convert::find_program(&resources)?)
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(match version {
        Ok(version) => ConverterStatus::Ready { version },
        Err(ConvertError::NotFound) => ConverterStatus::Missing,
        Err(_) => ConverterStatus::Broken,
    })
}

#[tauri::command]
pub fn new_document(state: State<'_, AppState>) {
    // Nach einem Neuladen der Seite wartet niemand mehr auf das Ergebnis.
    state.cancel_import();
    *state.document() = OpenDocument::default();
}

/// Liefert den Text oder `None`, wenn der Dialog abgebrochen wurde.
#[tauri::command]
pub async fn open_document(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let Some(selected) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Markdown", EXTENSIONS)
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = selected.into_path().map_err(|error| error.to_string())?;
    state.load_document(&path).map(Some)
}

/// Öffnet die vom System übergebene Datei. Liefert `None`, wenn keine wartet.
#[tauri::command]
pub async fn open_requested(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let path = state.requested().take();
    path.map(|path| state.load_document(&path)).transpose()
}

/// Liefert `false`, wenn der Dialog abgebrochen wurde.
#[tauri::command]
pub async fn save_document(
    window: WebviewWindow,
    state: State<'_, AppState>,
    text: String,
    choose_path: bool,
) -> Result<bool, String> {
    let current = state.document().clone();
    let texts = state.texts();
    let resolution = match &current.file {
        Some(file) if !choose_path => document::resolve_conflicts(
            &file.path,
            file.fingerprint,
            &text,
            current.format,
            |conflict| ask_about_conflict(&window, texts, &current.name(texts), conflict),
        )
        .map_err(|error| error.message(texts))?,
        _ => Resolution::SaveAs,
    };
    let path = match (resolution, &current.file) {
        (Resolution::Cancel, _) => return Ok(false),
        (Resolution::Write, Some(file)) => file.path.clone(),
        _ => {
            let Some(selected) = window
                .dialog()
                .file()
                .set_parent(&window)
                .add_filter("Markdown", EXTENSIONS)
                .set_file_name(current.name(texts))
                .blocking_save_file()
            else {
                return Ok(false);
            };
            selected.into_path().map_err(|error| error.to_string())?
        }
    };
    let fingerprint =
        document::save(&path, &text, current.format).map_err(|error| error.message(texts))?;
    state.document().file = Some(OpenFile { path, fingerprint });
    Ok(true)
}

fn ask_about_conflict(
    window: &WebviewWindow,
    texts: &Texts,
    name: &str,
    conflict: Conflict,
) -> Resolution {
    let (title, (before, after), write) = match conflict {
        Conflict::Changed => (texts.changed_title, texts.changed_question, texts.overwrite),
        Conflict::Missing => (
            texts.missing_title,
            texts.missing_question,
            texts.create_again,
        ),
    };
    let message = format!("{before}{name}{after}");
    // Vorn steht die Vorauswahl, deshalb der Weg, bei dem nichts verloren geht.
    match ask(window, title, message, [texts.save_as, write, texts.cancel]) {
        Answer::First => Resolution::SaveAs,
        Answer::Second => Resolution::Write,
        Answer::Cancel => Resolution::Cancel,
    }
}

enum Answer {
    First,
    Second,
    Cancel,
}

/// Die letzte der drei Antworten ist der Abbruch.
fn ask(window: &WebviewWindow, title: &str, message: String, answers: [&str; 3]) -> Answer {
    let [first, second, cancel] = answers;
    let result = window
        .dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            first.into(),
            second.into(),
            cancel.into(),
        ))
        .parent(window)
        .blocking_show_with_result();
    match result {
        MessageDialogResult::Yes => Answer::First,
        MessageDialogResult::No => Answer::Second,
        MessageDialogResult::Custom(label) if label == first => Answer::First,
        MessageDialogResult::Custom(label) if label == second => Answer::Second,
        // Alles Unklare gilt als Abbruch, damit nie versehentlich Text verloren geht.
        _ => Answer::Cancel,
    }
}

/// Liefert `false`, wenn der Dialog abgebrochen wurde.
#[tauri::command]
pub async fn choose_import(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let resources = window
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    let program =
        convert::find_program(&resources).map_err(|error| error.message(state.texts()))?;
    let Some(selected) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(state.texts().documents, convert::EXTENSIONS)
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    let path = selected.into_path().map_err(|error| error.to_string())?;
    let import = Import::new(program, path).map_err(|error| error.message(state.texts()))?;
    *state.import() = Some(Arc::new(import));
    Ok(true)
}

/// Wandelt die zuletzt gewählte Datei um. Liefert den Text eines neuen Dokuments
/// oder `None`, wenn die Umwandlung abgebrochen wurde.
#[tauri::command]
pub async fn convert_import(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let Some(import) = state.import().clone() else {
        return Ok(None);
    };
    let suggested_name = import.markdown_name();
    let text = tauri::async_runtime::spawn_blocking(move || import.convert(convert::LIMITS))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.message(state.texts()))?;
    if text.is_some() {
        *state.document() = OpenDocument {
            suggested_name,
            ..OpenDocument::default()
        };
    }
    Ok(text)
}

#[tauri::command]
pub fn cancel_import(state: State<'_, AppState>) {
    state.cancel_import();
}

#[tauri::command]
pub async fn ask_about_unsaved_changes(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<UnsavedChoice, String> {
    let texts = state.texts();
    let (before, after) = texts.unsaved_question;
    let message = format!("{before}{}{after}", state.document().name(texts));
    let answers = [texts.save, texts.discard, texts.cancel];
    Ok(match ask(&window, texts.unsaved_title, message, answers) {
        Answer::First => UnsavedChoice::Save,
        Answer::Second => UnsavedChoice::Discard,
        Answer::Cancel => UnsavedChoice::Cancel,
    })
}

/// Merkt sich den Zustand für das Schließen und zeigt ihn im Fenstertitel an.
#[tauri::command]
pub fn set_unsaved(
    window: WebviewWindow,
    state: State<'_, AppState>,
    unsaved: bool,
) -> Result<DocumentStatus, String> {
    state.unsaved.store(unsaved, Ordering::SeqCst);
    show_status(&window, &state)
}

/// Stellt Menü, Dialoge und den Namen neuer Dateien auf die Sprache der Oberfläche um.
#[tauri::command]
pub fn set_language(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    language: Language,
) -> Result<DocumentStatus, String> {
    if *state.language() != language {
        menu::build(&app, language.texts())
            .and_then(|menu| app.set_menu(menu))
            .map_err(|error| error.to_string())?;
        *state.language() = language;
    }
    show_status(&window, &state)
}

fn show_status(window: &WebviewWindow, state: &AppState) -> Result<DocumentStatus, String> {
    let marker = if state.has_unsaved_changes() {
        "• "
    } else {
        ""
    };
    let status = {
        let document = state.document();
        DocumentStatus {
            name: document.name(state.texts()),
            is_new: document.file.is_none(),
        }
    };
    window
        .set_title(&format!("{marker}{} – Markdown Nook", status.name))
        .map_err(|error| error.to_string())?;
    Ok(status)
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use std::fs;

    #[test]
    fn keeps_the_open_document_if_loading_fails() {
        let dir = TestDir::new("commands-load");
        let good = dir.file("Gut.md");
        let broken = dir.file("Kaputt.md");
        fs::write(&good, "# Grüße\r\n").unwrap();
        fs::write(&broken, [0xff, 0xfe]).unwrap();
        let state = AppState::default();

        assert_eq!(state.load_document(&good).unwrap(), "# Grüße\n");
        assert!(state.load_document(&broken).is_err());
        assert!(state.load_document(&dir.file("Fehlt.md")).is_err());
        assert_eq!(state.document_path(), Some(good));
    }

    #[test]
    fn opens_only_the_latest_requested_file_once() {
        let state = AppState::default();
        state.request_document("a.md".into());
        state.request_document("b.md".into());
        assert_eq!(state.requested().take(), Some("b.md".into()));
        assert_eq!(state.requested().take(), None);
    }
}
