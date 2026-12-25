mod commands;
mod convert;
mod document;
mod images;
mod menu;
mod navigation;
#[cfg(target_os = "macos")]
mod quit;
#[cfg(test)]
mod test_dir;
mod texts;
mod updates;

use commands::AppState;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use texts::Language;

/// Ereignis an die Oberfläche; der Inhalt ist die Kennung der Aktion.
const ACTION_EVENT: &str = "action";
#[cfg(target_os = "macos")]
const OPEN_REQUESTED: &str = "open-requested";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(navigation::guard())
        .register_asynchronous_uri_scheme_protocol(images::SCHEME, |context, request, responder| {
            let document = context.app_handle().state::<AppState>().document_path();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(images::respond(document.as_deref(), &request));
            });
        })
        .manage(AppState::default())
        .manage(updates::FoundUpdate::default())
        .menu(|app| menu::build(app, Language::default().texts()))
        .on_menu_event(|app, event| match event.id().as_ref() {
            menu::QUIT => {
                if !ask_before_closing(app) {
                    app.exit(0);
                }
            }
            action => send_action(app, action),
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if ask_before_closing(window.app_handle()) {
                    api.prevent_close();
                }
            }
        })
        .setup(|app| {
            // Ohne die Nachfrage ist die App trotzdem brauchbar, deshalb kein Abbruch.
            #[cfg(target_os = "macos")]
            if let Err(error) = quit::ask_before_terminating(app.handle()) {
                eprintln!("Beenden über das Dock fragt nicht nach: {error}");
            }
            // macOS übergibt Dateien als Ereignis, andere Systeme als Startargument.
            if cfg!(not(target_os = "macos")) {
                if let Some(path) = std::env::args_os().nth(1) {
                    app.state::<AppState>().request_document(path.into());
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::new_document,
            commands::open_document,
            commands::open_requested,
            commands::save_document,
            commands::choose_import,
            commands::convert_import,
            commands::cancel_import,
            commands::ask_about_unsaved_changes,
            commands::set_unsaved,
            commands::set_language,
            commands::tech_versions,
            commands::converter_status,
            commands::quit,
            updates::check_for_update,
            updates::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("Die Anwendung konnte nicht gestartet werden")
        .run(|app, event| match event {
            // Der Prozess würde sonst nach dem Beenden der App weiterlaufen.
            RunEvent::Exit => app.state::<AppState>().cancel_import(),
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => open_from_system(app, &urls),
            _ => {}
        });
}

/// Beim Start ist die Oberfläche noch nicht bereit und fragt dann selbst nach der Datei.
#[cfg(target_os = "macos")]
fn open_from_system(app: &AppHandle, urls: &[tauri::Url]) {
    // Die App hat nur ein Fenster, deshalb zählt nur die erste Datei.
    let Some(path) = urls.iter().find_map(|url| url.to_file_path().ok()) else {
        return;
    };
    app.state::<AppState>().request_document(path);
    send_action(app, OPEN_REQUESTED);
    show_window(app);
}

/// Beim Abmelden kann die App ausgeblendet, minimiert oder im Hintergrund sein.
#[cfg(target_os = "macos")]
fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let result = app
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus());
    if let Err(error) = result {
        eprintln!("Fenster konnte nicht gezeigt werden: {error}");
    }
}

/// Übergibt an die Oberfläche, falls ungespeicherte Änderungen vorliegen.
fn ask_before_closing(app: &AppHandle) -> bool {
    let unsaved = app.state::<AppState>().has_unsaved_changes();
    if unsaved {
        #[cfg(target_os = "macos")]
        show_window(app);
        send_action(app, menu::QUIT);
    }
    unsaved
}

fn send_action(app: &AppHandle, action: &str) {
    if let Err(error) = app.emit(ACTION_EVENT, action) {
        eprintln!("Aktion '{action}' konnte nicht übergeben werden: {error}");
    }
}
