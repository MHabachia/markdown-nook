//! Updates suchen, herunterladen und installieren. Adresse und öffentlicher
//! Schlüssel stehen in `tauri.conf.json`; die Oberfläche kann beides nicht ändern.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Gilt je Datenpaket, damit ein langsamer Download nicht abbricht, ein hängender aber schon.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Kennung für die Oberfläche, die daraus den Text in ihrer Sprache macht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateError {
    NotChecked,
    /// Der Server ist erreichbar, bietet aber keine Update-Datei an.
    NoneOffered,
    NotDownloaded,
    NotTrusted,
    #[cfg(target_os = "macos")]
    WrongFolder,
    NotInstalled,
}

/// Das zuletzt gefundene Update.
#[derive(Default)]
pub struct FoundUpdate(Mutex<Option<Update>>);

impl FoundUpdate {
    fn get(&self) -> Option<Update> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, update: Option<Update>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    }
}

/// Liefert die neue Version oder `None`, wenn die App aktuell ist.
#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    found: State<'_, FoundUpdate>,
) -> Result<Option<String>, UpdateError> {
    let update = search(&app).await.map_err(|error| {
        eprintln!("Suche nach Updates fehlgeschlagen: {error}");
        search_error(&error)
    })?;
    let version = update.as_ref().map(|update| update.version.clone());
    found.set(update);
    Ok(version)
}

async fn search(app: &AppHandle) -> Result<Option<Update>, Error> {
    app.updater_builder()
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
        })
        .build()?
        .check()
        .await
}

/// Installiert das gefundene Update und startet die App neu. Meldet unterwegs den
/// Fortschritt in Prozent, falls die Größe bekannt ist.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    found: State<'_, FoundUpdate>,
    on_progress: Channel<u8>,
) -> Result<(), UpdateError> {
    let update = found.get().ok_or(UpdateError::NotInstalled)?;
    install(update, on_progress).await.map_err(|error| {
        eprintln!("Update fehlgeschlagen: {error}");
        install_error(&error)
    })?;
    // Unter Windows beendet schon das Installationsprogramm die App und startet sie neu.
    app.request_restart();
    Ok(())
}

async fn install(update: Update, on_progress: Channel<u8>) -> Result<(), Error> {
    let mut received = 0;
    let mut shown = None;
    let package = update
        .download(
            |length, total| {
                received += length as u64;
                let current = percent(received, total);
                if current != shown {
                    shown = current;
                    // Die Anzeige ist verzichtbar, der Download läuft auch ohne sie weiter.
                    if let Some(Err(error)) = current.map(|value| on_progress.send(value)) {
                        eprintln!("Fortschritt konnte nicht gemeldet werden: {error}");
                    }
                }
            },
            || {},
        )
        .await?;
    tauri::async_runtime::spawn_blocking(move || update.install(package)).await?
}

fn percent(received: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    u8::try_from(received.min(total) * 100 / total).ok()
}

fn search_error(error: &Error) -> UpdateError {
    match error {
        Error::ReleaseNotFound => UpdateError::NoneOffered,
        _ => UpdateError::NotChecked,
    }
}

fn install_error(error: &Error) -> UpdateError {
    match error {
        Error::Reqwest(_) | Error::Network(_) => UpdateError::NotDownloaded,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => UpdateError::NotTrusted,
        #[cfg(target_os = "macos")]
        Error::Io(_) | Error::TempDirNotOnSameMountPoint => UpdateError::WrongFolder,
        _ => UpdateError::NotInstalled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_progress_only_with_known_size() {
        assert_eq!(percent(0, Some(200)), Some(0));
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(200, Some(200)), Some(100));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(50, None), None);
        assert_eq!(percent(50, Some(0)), None);
    }

    #[test]
    fn distinguishes_missing_updates_from_connection_problems() {
        assert_eq!(
            search_error(&Error::ReleaseNotFound),
            UpdateError::NoneOffered
        );
        assert_eq!(
            search_error(&Error::Network("offline".into())),
            UpdateError::NotChecked
        );
    }

    #[test]
    fn distinguishes_network_and_signature_errors() {
        assert_eq!(
            install_error(&Error::Network("404".into())),
            UpdateError::NotDownloaded
        );
        let mismatch = Error::SignedVersionMismatch {
            signed: "0.2.0".into(),
            announced: "9.0.0".into(),
        };
        for error in [mismatch, Error::MissingSignedVersion] {
            assert_eq!(install_error(&error), UpdateError::NotTrusted);
        }
        assert_eq!(
            install_error(&Error::BinaryNotFoundInArchive),
            UpdateError::NotInstalled
        );
    }

    #[test]
    fn sends_the_names_used_by_the_interface() {
        let name = |error| serde_json::to_value(error).unwrap();
        assert_eq!(name(UpdateError::NoneOffered), "noneOffered");
        assert_eq!(name(UpdateError::NotTrusted), "notTrusted");
    }
}
