//! Laden und Speichern von Textdateien, unabhängig von Oberfläche und Tauri.

use std::fs::{self, File, OpenOptions, Permissions};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::LazyLock;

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

/// Inhalt einer Datei auf dem Datenträger als Länge und Prüfsumme. Erkennt versehentliche
/// Änderungen, schützt nicht vor Angriffen und gilt nur bis zum Ende des Programms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    length: u64,
    hash: u64,
}

impl Fingerprint {
    /// Liefert `None`, wenn es die Datei nicht gibt.
    fn of_file(path: &Path) -> io::Result<Option<Self>> {
        match File::open(path) {
            Ok(file) => Self::read(file).map(Some),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Liest in Stücken, weil die fremde Fassung beliebig groß sein kann.
    fn read(mut source: impl Read) -> io::Result<Self> {
        const CHUNK: u64 = 64 * 1024;
        static STATE: LazyLock<RandomState> = LazyLock::new(RandomState::new);

        let mut hasher = STATE.build_hasher();
        let mut length = 0;
        let mut chunk = Vec::new();
        loop {
            // Füllt jedes Stück ganz, sonst hinge die Prüfsumme von der Aufteilung ab.
            chunk.clear();
            let count = source.by_ref().take(CHUNK).read_to_end(&mut chunk)?;
            if count == 0 {
                break;
            }
            hasher.write(&chunk);
            length += count as u64;
        }
        Ok(Self {
            length,
            hash: hasher.finish(),
        })
    }
}

/// Eine geladene Datei, siehe `decode`.
#[derive(Debug)]
pub struct Loaded {
    pub text: String,
    pub format: Format,
    pub fingerprint: Fingerprint,
}

/// Was ein anderes Programm mit der offenen Datei gemacht hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Changed,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Write,
    SaveAs,
    Cancel,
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
pub fn load(path: &Path) -> Result<Loaded, DocumentError> {
    let bytes = read_limited(path, MAX_SIZE)
        .map_err(DocumentError::Read)?
        .ok_or(DocumentError::TooLarge)?;
    let fingerprint = Fingerprint::read(&bytes[..]).map_err(DocumentError::Read)?;
    let (text, format) = decode(bytes)?;
    Ok(Loaded {
        text,
        format,
        fingerprint,
    })
}

/// Liefert `None`, wenn die Datei größer als `limit` Byte ist.
pub fn read_limited(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    // Begrenzt das Lesen selbst, weil die Datei seit einer Abfrage der Größe wachsen kann.
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

/// Ruft `ask` auf, wenn die Datei nicht mehr dem Stand `known` entspricht. Danach wird erneut
/// verglichen, weil sie sich während der Frage wieder ändern kann.
pub fn resolve_conflicts(
    path: &Path,
    known: Fingerprint,
    text: &str,
    format: Format,
    mut ask: impl FnMut(Conflict) -> Resolution,
) -> Result<Resolution, DocumentError> {
    let new = Fingerprint::read(&encode(text, format)[..]).map_err(DocumentError::Write)?;
    let mut accepted = Some(known);
    loop {
        let found = Fingerprint::of_file(path).map_err(DocumentError::Write)?;
        if found == accepted || found == Some(new) {
            return Ok(Resolution::Write);
        }
        let conflict = match found {
            Some(_) => Conflict::Changed,
            None => Conflict::Missing,
        };
        match ask(conflict) {
            Resolution::Write => accepted = found,
            other => return Ok(other),
        }
    }
}

/// Ersetzt die Datei erst, wenn der neue Inhalt vollständig geschrieben ist.
/// So bleibt bei einem Fehler die alte Fassung erhalten.
pub fn save(path: &Path, text: &str, format: Format) -> Result<Fingerprint, DocumentError> {
    let bytes = encode(text, format);
    replace_file(path, &bytes)
        .and_then(|()| Fingerprint::read(&bytes[..]))
        .map_err(DocumentError::Write)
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

    let temporary = target.with_file_name(format!(".markdown-nook-{}.tmp", std::process::id()));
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
        let loaded = load(&path).unwrap();
        assert_eq!((loaded.text.as_str(), loaded.format), ("zwei\n", format));
        assert_eq!(dir.entries(), 1);
    }

    /// Speichert "neu" und liefert die gestellten Fragen und das Ergebnis.
    fn resolve(path: &Path, known: Fingerprint, answer: Resolution) -> (Vec<Conflict>, Resolution) {
        let mut asked = Vec::new();
        let result = resolve_conflicts(path, known, "neu", Format::default(), |conflict| {
            asked.push(conflict);
            answer
        });
        (asked, result.unwrap())
    }

    #[test]
    fn does_not_ask_about_unchanged_files() {
        let dir = TestDir::new("unchanged");
        let path = dir.file("notiz.md");
        // Gemischte Zeilenenden werden beim Speichern vereinheitlicht, sind aber keine Änderung.
        for original in ["", "alt", "\u{feff}a\r\nb\r\nc\n"] {
            fs::write(&path, original).unwrap();
            let known = load(&path).unwrap().fingerprint;
            // Ein Abgleich schreibt oft denselben Inhalt mit neuer Zeit.
            fs::write(&path, original).unwrap();
            let result = resolve(&path, known, Resolution::Cancel);
            assert_eq!(result, (vec![], Resolution::Write));
        }

        let known = save(&path, "a\nb", Format::default()).unwrap();
        let result = resolve(&path, known, Resolution::Cancel);
        assert_eq!(result, (vec![], Resolution::Write));
    }

    #[test]
    fn asks_about_changed_and_missing_files() {
        let dir = TestDir::new("changed");
        let path = dir.file("notiz.md");
        let known = save(&path, "alt", Format::default()).unwrap();
        for answer in [Resolution::Write, Resolution::SaveAs, Resolution::Cancel] {
            for changed in ["ALT", "länger als vorher", ""] {
                fs::write(&path, changed).unwrap();
                let result = resolve(&path, known, answer);
                assert_eq!(result, (vec![Conflict::Changed], answer));
                assert_eq!(fs::read_to_string(&path).unwrap(), changed);
            }
            fs::remove_file(&path).unwrap();
            let result = resolve(&path, known, answer);
            assert_eq!(result, (vec![Conflict::Missing], answer));
        }
    }

    #[test]
    fn does_not_ask_if_the_file_already_has_the_new_text() {
        let dir = TestDir::new("same");
        let path = dir.file("notiz.md");
        let known = save(&path, "alt", Format::default()).unwrap();
        fs::write(&path, "neu").unwrap();
        let result = resolve(&path, known, Resolution::Cancel);
        assert_eq!(result, (vec![], Resolution::Write));
    }

    #[test]
    fn asks_again_if_the_file_changes_during_the_question() {
        let dir = TestDir::new("again");
        let path = dir.file("notiz.md");
        let known = save(&path, "alt", Format::default()).unwrap();
        fs::write(&path, "fremd").unwrap();
        let mut asked = Vec::new();
        let result = resolve_conflicts(&path, known, "neu", Format::default(), |conflict| {
            asked.push(conflict);
            if asked.len() == 1 {
                fs::remove_file(&path).unwrap();
            }
            Resolution::Write
        });
        assert_eq!(result.unwrap(), Resolution::Write);
        assert_eq!(asked, [Conflict::Changed, Conflict::Missing]);
    }

    #[test]
    fn does_not_write_if_the_file_cannot_be_compared() {
        let dir = TestDir::new("compare");
        let path = dir.file("notiz.md");
        let known = save(&path, "alt", Format::default()).unwrap();
        fs::remove_file(&path).unwrap();
        // Ein Ordner lässt sich auf keinem System als Datei lesen.
        fs::create_dir(&path).unwrap();
        let result = resolve_conflicts(&path, known, "neu", Format::default(), |_| {
            panic!("fragt nicht")
        });
        assert!(matches!(result, Err(DocumentError::Write(_))));
    }

    #[test]
    fn fingerprint_does_not_depend_on_the_size_of_the_reads() {
        struct Slow<'a>(&'a [u8]);
        impl Read for Slow<'_> {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                let count = buffer.len().min(777);
                self.0.read(&mut buffer[..count])
            }
        }
        let bytes = vec![7; 200_000];
        let whole = Fingerprint::read(&bytes[..]).unwrap();
        assert_eq!(Fingerprint::read(Slow(&bytes)).unwrap(), whole);
        assert_ne!(Fingerprint::read(&bytes[1..]).unwrap(), whole);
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

        let known = load(&link).unwrap().fingerprint;
        fs::write(&path, "fremd").unwrap();
        let (asked, _) = resolve(&link, known, Resolution::Write);
        assert_eq!(asked, [Conflict::Changed]);
        save(&link, "neu", Format::default()).unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&path).unwrap(), b"neu");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
