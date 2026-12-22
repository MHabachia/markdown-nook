//! Liefert Bilder für die Vorschau, aber nur aus dem Ordner des geöffneten Dokuments.

use std::fs;
use std::path::{Component, Path, PathBuf};

use tauri::http::{header, Request, Response, StatusCode};
use tauri::Url;

use crate::document;

pub const SCHEME: &str = "document-image";
const MAX_SIZE: u64 = 50 * 1024 * 1024;

pub fn respond(document: Option<&Path>, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let image = document
        .zip(requested_path(&request.uri().to_string()))
        .and_then(|(document, relative)| load(document, &relative));
    let mut response = Response::default();
    match image {
        Some((bytes, mime)) => {
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
            *response.body_mut() = bytes;
        }
        None => *response.status_mut() = StatusCode::NOT_FOUND,
    }
    response
}

fn requested_path(uri: &str) -> Option<String> {
    let url = Url::parse(uri).ok()?;
    let (_, path) = url.query_pairs().find(|(key, _)| key == "path")?;
    Some(path.into_owned())
}

fn load(document: &Path, relative: &str) -> Option<(Vec<u8>, &'static str)> {
    let path = resolve(document, relative)?;
    let mime = mime_type(&path)?;
    // Das Lesen einer Pipe würde endlos warten.
    if !fs::metadata(&path).ok()?.is_file() {
        return None;
    }
    Some((document::read_limited(&path, MAX_SIZE).ok()??, mime))
}

/// Liefert den Pfad nur, wenn er auch nach Auflösen von `..` und Verknüpfungen
/// im Ordner des Dokuments liegt.
fn resolve(document: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    // Vor jedem Dateizugriff prüfen: Unter Windows würde schon das Auflösen von
    // `\\server\freigabe` eine Verbindung zu diesem Server aufbauen.
    let is_absolute = relative
        .components()
        .any(|part| matches!(part, Component::Prefix(_) | Component::RootDir));
    if is_absolute {
        return None;
    }
    let folder = fs::canonicalize(document.parent()?).ok()?;
    let path = fs::canonicalize(folder.join(relative)).ok()?;
    path.starts_with(&folder).then_some(path)
}

fn mime_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn request(uri: &str) -> Request<Vec<u8>> {
        Request::builder().uri(uri).body(Vec::new()).unwrap()
    }

    #[test]
    fn serves_images_from_document_folder_and_subfolders() {
        let dir = TestDir::new("images");
        let document = dir.file("notiz.md");
        fs::create_dir(dir.file("bilder")).unwrap();
        fs::write(dir.file("bilder/mein bild ä+1.PNG"), b"bild").unwrap();

        let response = respond(
            Some(&document),
            &request("document-image://localhost/?path=bilder%2Fmein%20bild%20%C3%A4%2B1.PNG&v=3"),
        );

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(response.body(), b"bild");
    }

    #[test]
    fn rejects_paths_outside_document_folder() {
        let dir = TestDir::new("images-outside");
        let folder = dir.file("dokumente");
        fs::create_dir(&folder).unwrap();
        let secret = dir.file("geheim.png");
        fs::write(&secret, b"geheim").unwrap();
        let document = folder.join("notiz.md");

        assert!(load(&document, "../geheim.png").is_none());
        assert!(load(&document, secret.to_str().unwrap()).is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, folder.join("link.png")).unwrap();
            assert!(load(&document, "link.png").is_none());
        }
    }

    #[test]
    fn rejects_other_file_types_and_missing_files() {
        let dir = TestDir::new("images-types");
        let document = dir.file("notiz.md");
        fs::write(dir.file("daten.txt"), b"text").unwrap();
        fs::write(dir.file("ohne-endung"), b"text").unwrap();

        for name in ["daten.txt", "ohne-endung", "fehlt.png", "", "."] {
            assert!(load(&document, name).is_none(), "{name}");
        }
    }

    #[test]
    fn rejects_folders_and_too_large_images() {
        let dir = TestDir::new("images-limit");
        let document = dir.file("notiz.md");
        fs::create_dir(dir.file("ordner.png")).unwrap();
        let large = fs::File::create(dir.file("gross.png")).unwrap();
        large.set_len(MAX_SIZE + 1).unwrap();

        assert!(load(&document, "ordner.png").is_none());
        assert!(load(&document, "gross.png").is_none());
    }

    #[test]
    fn returns_not_found_without_document_or_path() {
        let dir = TestDir::new("images-none");
        let document = dir.file("notiz.md");
        let with_path = request("document-image://localhost/?path=a.png");
        let without_path = request("document-image://localhost/");

        assert_eq!(respond(None, &with_path).status(), StatusCode::NOT_FOUND);
        assert_eq!(
            respond(Some(&document), &without_path).status(),
            StatusCode::NOT_FOUND
        );
    }
}
