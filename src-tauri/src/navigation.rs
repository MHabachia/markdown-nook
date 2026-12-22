//! Das Fenster zeigt nur die eigene Oberfläche. Links öffnen im Standardbrowser.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Url, Webview, Wry};

use crate::commands::AppState;

#[derive(Debug, PartialEq, Eq)]
enum Target {
    App,
    External,
    Blocked,
}

pub fn guard() -> TauriPlugin<Wry> {
    Builder::new("navigation-guard")
        .on_navigation(is_allowed)
        .build()
}

fn is_allowed(webview: &Webview, url: &Url) -> bool {
    let app = webview.app_handle();
    match classify(url, app.config().build.dev_url.as_ref()) {
        // Ein Neuladen über das Kontextmenü würde ungespeicherten Text verwerfen.
        Target::App => !app.state::<AppState>().has_unsaved_changes(),
        Target::External => {
            if let Err(error) = tauri_plugin_opener::open_url(url.as_str(), None::<&str>) {
                eprintln!("Link konnte nicht geöffnet werden: {error}");
            }
            false
        }
        Target::Blocked => false,
    }
}

fn classify(url: &Url, dev_url: Option<&Url>) -> Target {
    let is_app_origin = url.scheme() == "tauri"
        || url.host_str() == Some("tauri.localhost")
        || dev_url.is_some_and(|dev| dev.origin() == url.origin());
    if is_app_origin {
        return match url.path() {
            "" | "/" | "/index.html" => Target::App,
            _ => Target::Blocked,
        };
    }
    match url.scheme() {
        "http" | "https" | "mailto" => Target::External,
        _ => Target::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(url: &str) -> Target {
        let dev_url = Url::parse("http://127.0.0.1:1430").unwrap();
        classify(&Url::parse(url).unwrap(), Some(&dev_url))
    }

    #[test]
    fn allows_only_the_app_page_in_the_window() {
        for url in [
            "tauri://localhost",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "http://127.0.0.1:1430/",
        ] {
            assert_eq!(target(url), Target::App, "{url}");
        }
        assert_eq!(target("tauri://localhost/andere.md"), Target::Blocked);
    }

    #[test]
    fn opens_only_web_and_mail_links_externally() {
        for url in [
            "https://example.com/a",
            "http://example.com",
            "mailto:a@example.com",
        ] {
            assert_eq!(target(url), Target::External, "{url}");
        }
        for url in [
            "file:///etc/hosts",
            "javascript:alert(1)",
            "data:text/html,x",
            "smb://server/x",
            "document-image://localhost/?path=a.svg",
        ] {
            assert_eq!(target(url), Target::Blocked, "{url}");
        }
    }
}
