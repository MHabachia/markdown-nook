//! Umwandlung anderer Formate nach Markdown mit dem mitgelieferten Programm
//! MarkItDown, unabhängig von Oberfläche und Tauri. Den Ordner mit Python und
//! allen Bibliotheken baut `scripts/converter/build.mjs`.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::document;
use crate::texts::Texts;

pub const EXTENSIONS: &[&str] = &["docx", "pptx", "xlsx", "pdf"];

pub const LIMITS: Limits = Limits {
    time: Duration::from_secs(120),
    output: 20 * 1024 * 1024,
};

/// Für Fehlerausgaben und die Version reicht ein Teil.
const MAX_MESSAGE_OUTPUT: usize = 1024 * 1024;
/// Beim ersten Start nach Installation oder Update prüft das System alle Dateien.
const VERSION_TIME: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

const FOLDER: &str = "converter";
#[cfg(windows)]
const PYTHON: &str = "python.exe";
#[cfg(not(windows))]
const PYTHON: &str = "bin/python3.13";
/// `-I` schließt Pakete und Einstellungen des Nutzers aus. `-B` verhindert neue Dateien im
/// App-Ordner, sie würden auf dem Mac die Signatur der App ungültig machen.
const MARKITDOWN: [&str; 6] = ["-I", "-B", "-X", "utf8", "-m", "markitdown"];

#[derive(Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    /// Größe des Ergebnisses in Byte.
    pub output: usize,
}

#[derive(Debug)]
pub enum ConvertError {
    NotFound,
    Unsupported,
    Timeout,
    TooLarge,
    Empty,
    Failed,
    Read(io::Error),
    Process(io::Error),
}

impl ConvertError {
    pub fn message(&self, texts: &Texts) -> String {
        let reason = match self {
            Self::NotFound => texts.converter_missing.into(),
            Self::Unsupported => texts.unsupported.into(),
            Self::Timeout => texts.timeout.into(),
            Self::TooLarge => texts.too_large.into(),
            Self::Empty => texts.no_text.into(),
            Self::Failed => texts.conversion_failed.into(),
            Self::Read(error) => document::describe(error, texts),
            Self::Process(error) => format!("{} ({error})", texts.converter_not_started),
        };
        format!("{} {reason}", texts.not_imported)
    }
}

/// Eine gewählte Datei und der Prozess, der sie umwandelt.
pub struct Import {
    program: PathBuf,
    path: PathBuf,
    extension: &'static str,
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Import {
    pub fn new(program: PathBuf, path: PathBuf) -> Result<Self, ConvertError> {
        let extension = known_extension(&path).ok_or(ConvertError::Unsupported)?;
        Ok(Self {
            program,
            path,
            extension,
            cancelled: AtomicBool::new(false),
            child: Mutex::new(None),
        })
    }

    /// Vorschlag für den Namen des neuen Dokuments.
    pub fn markdown_name(&self) -> Option<String> {
        let stem = self.path.file_stem()?;
        Some(format!("{}.md", stem.to_string_lossy()))
    }

    /// Liefert den Text oder `None`, wenn die Umwandlung abgebrochen wurde.
    pub fn convert(&self, limits: Limits) -> Result<Option<String>, ConvertError> {
        let input = File::open(&self.path).map_err(ConvertError::Read)?;
        let Some((output, errors)) = self.start(input, limits)? else {
            return Ok(None);
        };
        let Some(status) = self.wait(limits.time)? else {
            return Ok(None);
        };
        let output = finish(output)?;
        let errors = finish(errors)?;

        if output.len() > limits.output {
            return Err(ConvertError::TooLarge);
        }
        if !status.success() {
            return Err(classify(&String::from_utf8_lossy(&errors)));
        }
        let (text, _) = document::decode(output).map_err(|_| ConvertError::Failed)?;
        let text = text.trim_start_matches('\n').trim_end();
        if text.is_empty() {
            return Err(ConvertError::Empty);
        }
        Ok(Some(format!("{text}\n")))
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(child) = self.child().as_mut() {
            stop(child);
        }
    }

    fn start(&self, input: File, limits: Limits) -> Result<Option<(Reader, Reader)>, ConvertError> {
        let mut command = command(&self.program);
        // Die Datei kommt über die Standardeingabe. So kann ihr Name nie als Option
        // oder Internetadresse gelten.
        command
            .args(["-x", &format!(".{}", self.extension)])
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Die Sperre gilt bis zum Eintragen, damit `cancel` keinen Prozess verpasst.
        let mut slot = self.child();
        if self.is_cancelled() {
            return Ok(None);
        }
        let child = slot.insert(command.spawn().map_err(ConvertError::Process)?);
        let stdout = child.stdout.take().expect("Ausgabe ist umgeleitet");
        let stderr = child.stderr.take().expect("Fehlerausgabe ist umgeleitet");
        Ok(Some((
            read_in_background(stdout, limits.output),
            read_in_background(stderr, MAX_MESSAGE_OUTPUT),
        )))
    }

    /// Liefert `None` nach einem Abbruch. Dann und nach Zeitablauf darf niemand auf die
    /// Ausgabe warten: Ein Unterprozess könnte sie noch offen halten.
    fn wait(&self, time: Duration) -> Result<Option<ExitStatus>, ConvertError> {
        let started = Instant::now();
        loop {
            if self.is_cancelled() {
                return Ok(None);
            }
            if let Some(child) = self.child().as_mut() {
                // Ein Abbruch kann seit der Prüfung oben den Prozess beendet haben.
                if let Some(status) = poll(child, started, time)? {
                    return Ok((!self.is_cancelled()).then_some(status));
                }
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn child(&self) -> MutexGuard<'_, Option<Child>> {
        self.child.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Version von MarkItDown, zum Beispiel "0.1.10".
pub fn version(program: &Path) -> Result<String, ConvertError> {
    read_version(program, VERSION_TIME)
}

fn read_version(program: &Path, time: Duration) -> Result<String, ConvertError> {
    let mut child = command(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(ConvertError::Process)?;
    let stdout = child.stdout.take().expect("Ausgabe ist umgeleitet");
    let output = read_in_background(stdout, MAX_MESSAGE_OUTPUT);
    let started = Instant::now();
    let status = loop {
        if let Some(status) = poll(&mut child, started, time)? {
            break status;
        }
        thread::sleep(POLL_INTERVAL);
    };
    let output = finish(output)?;
    if !status.success() {
        return Err(ConvertError::Failed);
    }
    // Die Ausgabe lautet "markitdown 0.1.10".
    String::from_utf8_lossy(&output)
        .split_whitespace()
        .nth(1)
        .map(str::to_string)
        .ok_or(ConvertError::Failed)
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.args(MARKITDOWN);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Liefert `None`, solange der Prozess läuft, und beendet ihn nach Ablauf der Zeit.
fn poll(
    child: &mut Child,
    started: Instant,
    time: Duration,
) -> Result<Option<ExitStatus>, ConvertError> {
    let status = child.try_wait().map_err(ConvertError::Process)?;
    if status.is_none() && started.elapsed() >= time {
        stop(child);
        return Err(ConvertError::Timeout);
    }
    Ok(status)
}

type Reader = JoinHandle<io::Result<Vec<u8>>>;

/// Behält höchstens ein Byte mehr als erlaubt, woran die Überschreitung erkennbar ist.
/// Der Rest wird verworfen, damit der Prozess nicht an einer vollen Leitung hängt.
fn read_in_background(mut source: impl Read + Send + 'static, limit: usize) -> Reader {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        source
            .by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        io::copy(&mut source, &mut io::sink())?;
        Ok(bytes)
    })
}

fn finish(reader: Reader) -> Result<Vec<u8>, ConvertError> {
    reader
        .join()
        .map_err(|_| ConvertError::Failed)?
        .map_err(ConvertError::Process)
}

fn stop(child: &mut Child) {
    if let Err(error) = child.kill().and_then(|()| child.wait()) {
        eprintln!("MarkItDown konnte nicht beendet werden: {error}");
    }
}

/// MarkItDown meldet jeden Fehler mit demselben Rückgabewert, nur der Name der
/// Ausnahme in der Fehlerausgabe unterscheidet sie.
fn classify(errors: &str) -> ConvertError {
    if errors.contains("UnsupportedFormatException") {
        ConvertError::Unsupported
    } else {
        ConvertError::Failed
    }
}

fn known_extension(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?;
    EXTENSIONS
        .iter()
        .copied()
        .find(|known| extension.eq_ignore_ascii_case(known))
}

/// Liefert das Python aus dem Ordner mit den Dateien der App.
pub fn find_program(resources: &Path) -> Result<PathBuf, ConvertError> {
    let packaged = resources.join(FOLDER);
    // Beim Entwickeln gibt es kein Paket, dort gilt der Ordner im Projekt.
    let in_project = cfg!(debug_assertions).then(project_folder);
    [Some(packaged), in_project]
        .into_iter()
        .flatten()
        .map(|folder| folder.join(PYTHON))
        .find(|program| program.is_file())
        .ok_or(ConvertError::NotFound)
}

fn project_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;
    use crate::texts::Language;
    use std::sync::Arc;
    use std::{env, fs};

    // Ersatz für MarkItDown, damit die Tests kein Python brauchen.
    #[cfg(unix)]
    mod script {
        pub const NAME: &str = "ersatz";
        pub const HEADER: &str = "#!/bin/sh\n";
        pub const PRINT_ARGUMENTS: &str = "echo \"$@\"\n";
        pub const COPY_INPUT: &str = "cat\n";
        pub const SLEEP: &str = "exec sleep 30\n";
    }
    #[cfg(windows)]
    mod script {
        pub const NAME: &str = "ersatz.cmd";
        pub const HEADER: &str = "@echo off\r\n";
        pub const PRINT_ARGUMENTS: &str = "echo %*\r\n";
        pub const COPY_INPUT: &str = "findstr \"^\"\r\n";
        pub const SLEEP: &str = "ping -n 30 127.0.0.1 >nul\r\n";
    }

    fn import(dir: &TestDir, commands: &str, content: &str) -> Import {
        let program = dir.file(script::NAME);
        fs::write(&program, format!("{}{commands}", script::HEADER)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = dir.file("--help Bericht.DOCX");
        fs::write(&path, content).unwrap();
        Import::new(program, path).unwrap()
    }

    #[test]
    fn passes_content_by_stdin_and_only_the_extension_as_argument() {
        let dir = TestDir::new("convert");
        let commands = format!("{}{}", script::PRINT_ARGUMENTS, script::COPY_INPUT);
        let import = import(&dir, &commands, "# Titel\n\nText\n\n\n");

        let text = import.convert(LIMITS).unwrap();

        assert_eq!(
            text.as_deref(),
            Some("-I -B -X utf8 -m markitdown -x .docx\n# Titel\n\nText\n")
        );
        assert_eq!(import.markdown_name().as_deref(), Some("--help Bericht.md"));
    }

    #[test]
    fn rejects_other_extensions() {
        for name in ["bild.png", "ohne", "alt.doc"] {
            let result = Import::new(PathBuf::from("markitdown"), PathBuf::from(name));
            assert!(matches!(result, Err(ConvertError::Unsupported)), "{name}");
        }
    }

    #[test]
    fn reports_empty_and_too_large_results() {
        let dir = TestDir::new("convert-size");
        let empty = import(&dir, script::COPY_INPUT, "\n\n");
        assert!(matches!(empty.convert(LIMITS), Err(ConvertError::Empty)));

        let large = import(&dir, script::COPY_INPUT, "1234567890\n");
        let limits = Limits {
            output: 5,
            ..LIMITS
        };
        assert!(matches!(large.convert(limits), Err(ConvertError::TooLarge)));
    }

    #[test]
    fn distinguishes_errors_of_the_converter() {
        let dir = TestDir::new("convert-errors");
        let unsupported = import(&dir, "echo UnsupportedFormatException>&2\nexit 1\n", "x");
        assert!(matches!(
            unsupported.convert(LIMITS),
            Err(ConvertError::Unsupported)
        ));
        let failed = import(&dir, "echo Text\nexit 1\n", "x");
        assert!(matches!(failed.convert(LIMITS), Err(ConvertError::Failed)));
    }

    #[test]
    fn reports_missing_file_and_program() {
        let dir = TestDir::new("convert-missing");
        let mut import = import(&dir, script::COPY_INPUT, "x");
        // Eine fehlende .cmd-Datei würde unter Windows erst `cmd.exe` melden, nicht der Start.
        import.program = dir.file(&format!("fehlt{}", env::consts::EXE_SUFFIX));
        assert!(matches!(
            import.convert(LIMITS),
            Err(ConvertError::Process(_))
        ));
        fs::remove_file(&import.path).unwrap();
        let error = import.convert(LIMITS).unwrap_err();
        assert_eq!(
            error.message(Language::En.texts()),
            "The file could not be converted: The file or folder was not found."
        );
    }

    #[test]
    fn stops_after_the_time_limit() {
        let dir = TestDir::new("convert-timeout");
        let import = import(&dir, script::SLEEP, "x");
        let limits = Limits {
            time: Duration::from_millis(100),
            ..LIMITS
        };
        let started = Instant::now();
        assert!(matches!(import.convert(limits), Err(ConvertError::Timeout)));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn cancels_before_and_during_the_conversion() {
        let dir = TestDir::new("convert-cancel");
        let early = import(&dir, script::COPY_INPUT, "x");
        early.cancel();
        assert_eq!(early.convert(LIMITS).unwrap(), None);
        assert!(early.child().is_none());

        let running = Arc::new(import(&dir, script::SLEEP, "x"));
        let started = Instant::now();
        let worker = thread::spawn({
            let running = Arc::clone(&running);
            move || running.convert(LIMITS)
        });
        while running.child().is_none() && started.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(5));
        }
        running.cancel();
        assert_eq!(worker.join().unwrap().unwrap(), None);
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn reads_the_version() {
        let dir = TestDir::new("convert-version");
        let version = |commands| {
            let program = import(&dir, commands, "x").program;
            read_version(&program, Duration::from_secs(10))
        };
        assert_eq!(version("echo markitdown 0.1.10\n").unwrap(), "0.1.10");
        assert!(matches!(version("echo x\n"), Err(ConvertError::Failed)));
        assert!(matches!(
            version("echo a b\nexit 1\n"),
            Err(ConvertError::Failed)
        ));

        let slow = import(&dir, script::SLEEP, "x").program;
        assert!(matches!(
            read_version(&slow, Duration::from_millis(100)),
            Err(ConvertError::Timeout)
        ));
    }

    #[test]
    fn finds_the_packaged_program() {
        let dir = TestDir::new("convert-find");
        let program = dir.file("converter").join(PYTHON);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, "").unwrap();
        let resources = dir.file("converter").parent().unwrap().to_path_buf();
        assert_eq!(find_program(&resources).unwrap(), program);
    }

    /// Prüft den echten Konverter, auf Wunsch den aus einer installierten App:
    /// `CONVERTER_DIR=<Ordner> cargo test -- --ignored`
    #[test]
    #[ignore = "braucht den Ordner aus scripts/converter/build.mjs"]
    fn converts_all_formats_with_the_real_converter() {
        let folder = env::var_os("CONVERTER_DIR").map_or_else(project_folder, PathBuf::from);
        let program = folder.join(PYTHON);
        assert_eq!(version(&program).unwrap(), "0.1.10");
        for extension in EXTENSIONS {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/fixtures/probe")
                .with_extension(extension);
            let import = Import::new(program.clone(), path).unwrap();
            let text = import.convert(LIMITS).unwrap().unwrap();
            assert!(text.contains("Grüße aus Köln"), "{extension}: {text}");
        }
    }
}
