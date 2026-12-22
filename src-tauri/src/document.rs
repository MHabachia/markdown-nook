//! Laden und Speichern von Textdateien, unabhängig von Oberfläche und Tauri.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::texts::Texts;

const BOM: &str = "\u{feff}";
/// Größere Dateien würden die Oberfläche blockieren. Die Zahl steht auch in `texts.rs`.
const MAX_SIZE: u64 = 20 * 1024 * 1024;

/// Eigenschaften der Datei, die der Editor nicht anzeigt, aber beim Speichern erhält.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Format {
    pub crlf: bool,
    pub bom: bool,
}

#[derive(Debug)]
pub enum DocumentError {
    NotUtf8,
    TooLarge,
    Read(io::Error),
    Write(io::Error),
}

impl DocumentError {
    pub fn message(&self, texts: &Texts) -> String {
        match self {
            Self::NotUtf8 => format!("{} {}", texts.not_opened, texts.not_utf8),
            Self::TooLarge => format!("{} {}", texts.not_opened, texts.file_too_large),
            Self::Read(error) => format!("{} {}", texts.not_opened, describe(error, texts)),
            Self::Write(error) => format!("{} {}", texts.not_saved, describe(error, texts)),
        }
    }
}

pub fn describe(error: &io::Error, texts: &Texts) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => texts.not_found.into(),
        io::ErrorKind::PermissionDenied => texts.permission_denied.into(),
        _ => error.to_string(),
    }
}

/// Liest eine Datei, siehe `decode`.
pub fn load(path: &Path) -> Result<(String, Format), DocumentError> {
    let bytes = read_limited(path, MAX_SIZE)
        .map_err(DocumentError::Read)?
        .ok_or(DocumentError::TooLarge)?;
    decode(bytes)
}

/// Liefert `None`, wenn die Datei größer als `limit` Byte ist.
pub fn read_limited(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    // Begrenzt das Lesen selbst, weil die Datei seit einer Abfrage der Größe wachsen kann.
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

/// Ersetzt die Datei erst, wenn der neue Inhalt vollständig geschrieben ist.
/// So bleibt bei einem Fehler die alte Fassung erhalten.
pub fn save(path: &Path, text: &str, format: Format) -> Result<(), DocumentError> {
    replace_file(path, &encode(text, format)).map_err(DocumentError::Write)
}

/// Der Text enthält danach nur `\n` als Zeilenende.
pub fn decode(bytes: Vec<u8>) -> Result<(String, Format), DocumentError> {
    let raw = String::from_utf8(bytes).map_err(|_| DocumentError::NotUtf8)?;
    let (body, bom) = match raw.strip_prefix(BOM) {
        Some(rest) => (rest, true),
        None => (raw.as_str(), false),
    };
    // Bei gemischten Zeilenenden gilt die häufigere Art.
    let crlf_count = body.matches("\r\n").count();
    let lf_count = body.matches('\n').count() - crlf_count;
    let format = Format {
        crlf: crlf_count > lf_count,
        bom,
    };
    Ok((body.replace("\r\n", "\n").replace('\r', "\n"), format))
}

fn encode(text: &str, format: Format) -> Vec<u8> {
    let mut output = String::with_capacity(text.len() + BOM.len());
    if format.bom {
        output.push_str(BOM);
    }
    if format.crlf {
        output.push_str(&text.replace('\n', "\r\n"));
    } else {
        output.push_str(text);
    }
    output.into_bytes()
}

fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Bei einer Verknüpfung wird das Ziel ersetzt, nicht die Verknüpfung selbst.
    let (target, permissions) = match fs::canonicalize(path) {
        Ok(target) => {
            let permissions = fs::metadata(&target)?.permissions();
            // Umbenennen würde den Schreibschutz sonst umgehen.
            if permissions.readonly() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            (target, Some(permissions))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => (path.to_path_buf(), None),
        Err(error) => return Err(error),
    };

    let temporary = target.with_file_name(format!(".markdown-editor-{}.tmp", std::process::id()));
    let mut file = create_temporary(&temporary, permissions.as_ref())?;

    let result = (|| {
        file.write_all(bytes)?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &target)
    })();

    if result.is_err() {
        // Der ursprüngliche Fehler ist wichtiger als ein Fehler beim Aufräumen.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Mit `permissions` ist die Datei schon beim Anlegen nicht offener als das Original.
/// Sonst könnten andere Nutzer den Inhalt lesen, bevor die Rechte gesetzt sind.
fn create_temporary(path: &Path, permissions: Option<&Permissions>) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(permissions) = permissions {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(permissions.mode() & 0o777);
    }
    #[cfg(not(unix))]
    let _ = permissions;
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use crate::texts::Language;

    #[test]
    fn keeps_bytes_for_consistent_files() {
        for original in [
            "",
            "# Titel\n\nÄöü 😀\n",
            "a\r\nb\r\n",
            "\u{feff}a\nb",
            "\u{feff}a\r\n",
        ] {
            let (text, format) = decode(original.into()).unwrap();
            assert!(!text.contains('\r') && !text.contains(BOM));
            assert_eq!(encode(&text, format), original.as_bytes());
        }
    }

    #[test]
    fn mixed_line_endings_use_the_more_frequent_kind() {
        let (text, format) = decode("a\r\nb\r\nc\nd\re".into()).unwrap();
        assert_eq!(text, "a\nb\nc\nd\ne");
        assert!(format.crlf);

        let (_, format) = decode("a\r\nb\nc\n".into()).unwrap();
        assert!(!format.crlf);
    }

    #[test]
    fn rejects_files_that_are_not_utf8() {
        assert!(matches!(
            decode(vec![0x66, 0xfc, 0x72]),
            Err(DocumentError::NotUtf8)
        ));
    }

    #[test]
    fn rejects_only_files_above_the_limit() {
        let dir = TestDir::new("limit");
        let path = dir.file("text.md");
        fs::write(&path, "12345").unwrap();
        assert_eq!(read_limited(&path, 5).unwrap(), Some(b"12345".to_vec()));
        assert_eq!(read_limited(&path, 4).unwrap(), None);

        File::create(&path).unwrap().set_len(MAX_SIZE + 1).unwrap();
        let error = load(&path).unwrap_err();
        assert_eq!(
            error.message(Language::En.texts()),
            "The file could not be opened: It is larger than 20 MB."
        );
    }

    #[cfg(unix)]
    #[test]
    fn creates_the_temporary_file_with_restricted_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TestDir::new("temporary");
        let path = dir.file("neu.tmp");
        let file = create_temporary(&path, Some(&Permissions::from_mode(0o600))).unwrap();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn reports_missing_file() {
        let dir = TestDir::new("missing");
        let error = load(&dir.file("fehlt.md")).unwrap_err();
        assert!(matches!(&error, DocumentError::Read(e) if e.kind() == io::ErrorKind::NotFound));
        assert_eq!(
            error.message(Language::De.texts()),
            "Die Datei konnte nicht geöffnet werden: Datei oder Ordner wurde nicht gefunden."
        );
        assert_eq!(
            error.message(Language::En.texts()),
            "The file could not be opened: The file or folder was not found."
        );
    }

    #[test]
    fn saves_new_and_existing_files_without_leftovers() {
        let dir = TestDir::new("save");
        let path = dir.file("notiz.md");
        let format = Format {
            crlf: true,
            bom: false,
        };

        save(&path, "eins\n", format).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"eins\r\n");

        save(&path, "zwei\n", format).unwrap();
        assert_eq!(load(&path).unwrap(), ("zwei\n".to_string(), format));
        assert_eq!(dir.entries(), 1);
    }

    #[test]
    fn does_not_overwrite_read_only_files() {
        let dir = TestDir::new("readonly");
        let path = dir.file("fest.md");
        fs::write(&path, "alt").unwrap();
        let original = fs::metadata(&path).unwrap().permissions();
        let mut read_only = original.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&path, read_only).unwrap();

        let error = save(&path, "neu", Format::default()).unwrap_err();

        assert_eq!(
            error.message(Language::En.texts()),
            "The file could not be saved: Permission denied."
        );
        assert_eq!(fs::read(&path).unwrap(), b"alt");
        assert_eq!(dir.entries(), 1);
        // Windows kann schreibgeschützte Dateien sonst nicht löschen.
        fs::set_permissions(&path, original).unwrap();
    }

    #[test]
    fn reports_missing_target_folder() {
        let dir = TestDir::new("folder");
        let error = save(&dir.file("fehlt/notiz.md"), "x", Format::default()).unwrap_err();
        assert!(matches!(error, DocumentError::Write(_)));
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions_and_symlinks() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let dir = TestDir::new("unix");
        let path = dir.file("ziel.md");
        let link = dir.file("link.md");
        fs::write(&path, "alt").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&path, &link).unwrap();

        save(&link, "neu", Format::default()).unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&path).unwrap(), b"neu");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
