//! Umwandlung anderer Formate nach Markdown mit dem mitgelieferten Programm
//! MarkItDown, unabhängig von Oberfläche und Tauri. Den Ordner mit Python, allen
//! Bibliotheken und dem Skript `python/convert.py` baut `scripts/converter/build.mjs`.

use std::env;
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
    input: 100 * 1024 * 1024,
    memory: 2 * 1024 * 1024 * 1024,
    output: 20 * 1024 * 1024,
};

/// Für die Version reicht ein Teil der Ausgabe.
const MAX_VERSION_OUTPUT: usize = 1024;
/// Beim ersten Start nach Installation oder Update prüft das System alle Dateien.
const VERSION_TIME: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

const FOLDER: &str = "converter";
#[cfg(windows)]
const PYTHON: &str = "python.exe";
#[cfg(not(windows))]
const PYTHON: &str = "bin/python3.13";
const SCRIPT: &str = "convert.py";
/// `-I` schließt Pakete und Einstellungen des Nutzers aus. `-B` verhindert neue Dateien im
/// App-Ordner, sie würden auf dem Mac die Signatur der App ungültig machen.
const PYTHON_OPTIONS: [&str; 4] = ["-I", "-B", "-X", "utf8"];

/// Mehr gibt der Prozess von der Umgebung nicht weiter. Ohne diese Angaben startet Python
/// unter Windows nicht zuverlässig oder findet keinen Ordner für temporäre Dateien.
#[cfg(windows)]
const ENVIRONMENT: &[&str] = &["SystemRoot", "TEMP", "TMP"];
#[cfg(not(windows))]
const ENVIRONMENT: &[&str] = &[];

// Rückgabewerte von `convert.py`.
const EXIT_UNSUPPORTED: i32 = 65;
const EXIT_MEMORY: i32 = 77;

#[derive(Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    /// Größe der Ausgangsdatei in Byte. Die Zahl steht auch in `texts.rs`.
    pub input: u64,
    /// Arbeitsspeicher des Prozesses in Byte.
    pub memory: u64,
    /// Größe des Ergebnisses in Byte.
    pub output: usize,
}

#[derive(Debug)]
pub enum ConvertError {
    NotFound,
    Unsupported,
    InputTooLarge,
    Memory,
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
            Self::InputTooLarge => texts.import_too_large.into(),
            Self::Memory => texts.needs_too_much_memory.into(),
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

/// Python und das Skript, das MarkItDown aufruft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    python: PathBuf,
    script: PathBuf,
}

impl Program {
    fn in_folder(folder: &Path) -> Self {
        Self {
            python: folder.join(PYTHON),
            script: folder.join(SCRIPT),
        }
    }

    fn is_complete(&self) -> bool {
        self.python.is_file() && self.script.is_file()
    }
}

/// Eine gewählte Datei und der Prozess, der sie umwandelt.
pub struct Import {
    program: Program,
    path: PathBuf,
    extension: &'static str,
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Import {
    pub fn new(program: Program, path: PathBuf) -> Result<Self, ConvertError> {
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
        if input.metadata().map_err(ConvertError::Read)?.len() > limits.input {
            return Err(ConvertError::InputTooLarge);
        }
        let Some(output) = self.start(input, limits)? else {
            return Ok(None);
        };
        let Some(status) = self.wait(limits.time)? else {
            return Ok(None);
        };
        let output = finish(output)?;

        if output.len() > limits.output {
            return Err(ConvertError::TooLarge);
        }
        if !status.success() {
            return Err(classify(status));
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

    fn start(&self, input: File, limits: Limits) -> Result<Option<Reader>, ConvertError> {
        let mut command = command(&self.program);
        // Die Datei kommt über die Standardeingabe. So kann ihr Name nie als Option
        // oder Internetadresse gelten.
        command
            .arg(format!(".{}", self.extension))
            .arg(limits.memory.to_string())
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        // Die Sperre gilt bis zum Eintragen, damit `cancel` keinen Prozess verpasst.
        let mut slot = self.child();
        if self.is_cancelled() {
            return Ok(None);
        }
        let child = slot.insert(command.spawn().map_err(ConvertError::Process)?);
        let stdout = child.stdout.take().expect("Ausgabe ist umgeleitet");
        Ok(Some(read_in_background(stdout, limits.output)))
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
pub fn version(program: &Program) -> Result<String, ConvertError> {
    read_version(program, VERSION_TIME)
}

fn read_version(program: &Program, time: Duration) -> Result<String, ConvertError> {
    let mut child = command(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(ConvertError::Process)?;
    let stdout = child.stdout.take().expect("Ausgabe ist umgeleitet");
    let output = read_in_background(stdout, MAX_VERSION_OUTPUT);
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

fn command(program: &Program) -> Command {
    let mut command = Command::new(&program.python);
    command.args(PYTHON_OPTIONS).arg(&program.script);
    // Einstellungen und Zugangsdaten des Nutzers gehen die Bibliotheken nichts an.
    command.env_clear();
    for name in ENVIRONMENT {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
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

fn classify(status: ExitStatus) -> ConvertError {
    match status.code() {
        Some(EXIT_UNSUPPORTED) => ConvertError::Unsupported,
        Some(EXIT_MEMORY) => ConvertError::Memory,
        _ => ConvertError::Failed,
    }
}

fn known_extension(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?;
    EXTENSIONS
        .iter()
        .copied()
        .find(|known| extension.eq_ignore_ascii_case(known))
}

/// Sucht im Ordner mit den Dateien der App.
pub fn find_program(resources: &Path) -> Result<Program, ConvertError> {
    let packaged = resources.join(FOLDER);
    // Beim Entwickeln gibt es kein Paket, dort gilt der Ordner im Projekt.
    let in_project = cfg!(debug_assertions).then(project_folder);
    [Some(packaged), in_project]
        .into_iter()
        .flatten()
        .map(|folder| Program::in_folder(&folder))
        .find(Program::is_complete)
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
    use std::fs;
    use std::sync::Arc;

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
        // Mit vollem Pfad, weil der Prozess keinen `PATH` bekommt.
        pub const COPY_INPUT: &str = "%SystemRoot%\\System32\\findstr.exe \"^\"\r\n";
        pub const SLEEP: &str = "%SystemRoot%\\System32\\ping.exe -n 30 127.0.0.1 >nul\r\n";
    }

    fn import(dir: &TestDir, commands: &str, content: &str) -> Import {
        let python = dir.file(script::NAME);
        fs::write(&python, format!("{}{commands}", script::HEADER)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = dir.file("--help Bericht.DOCX");
        fs::write(&path, content).unwrap();
        let script = PathBuf::from(SCRIPT);
        Import::new(Program { python, script }, path).unwrap()
    }

    #[test]
    fn passes_content_by_stdin_and_only_the_extension_as_argument() {
        let dir = TestDir::new("convert");
        let commands = format!("{}{}", script::PRINT_ARGUMENTS, script::COPY_INPUT);
        let import = import(&dir, &commands, "# Titel\n\nText\n\n\n");

        let text = import.convert(LIMITS).unwrap();

        assert_eq!(
            text.as_deref(),
            Some("-I -B -X utf8 convert.py .docx 2147483648\n# Titel\n\nText\n")
        );
        assert_eq!(import.markdown_name().as_deref(), Some("--help Bericht.md"));
    }

    #[test]
    fn rejects_other_extensions() {
        for name in ["bild.png", "ohne", "alt.doc"] {
            let result = Import::new(Program::in_folder(Path::new("")), PathBuf::from(name));
            assert!(matches!(result, Err(ConvertError::Unsupported)), "{name}");
        }
    }

    #[test]
    fn rejects_too_large_files_before_the_start() {
        let dir = TestDir::new("convert-input");
        let mut import = import(&dir, script::COPY_INPUT, "12345");
        let limits = |input| Limits { input, ..LIMITS };
        assert!(import.convert(limits(5)).is_ok());
        import.program = Program::in_folder(&dir.file("fehlt"));
        assert!(matches!(
            import.convert(limits(4)),
            Err(ConvertError::InputTooLarge)
        ));
    }

    #[test]
    fn hides_the_environment_of_the_user() {
        let dir = TestDir::new("convert-environment");
        let program = import(&dir, script::COPY_INPUT, "x").program;
        let command = command(&program);
        let names: Vec<_> = command.get_envs().map(|(name, _)| name).collect();
        assert!(names
            .iter()
            .all(|name| ENVIRONMENT.iter().any(|known| name == known)));

        // Cargo setzt diese Variable für jeden Test.
        #[cfg(unix)]
        let show = "echo \"[$CARGO_MANIFEST_DIR]\"\n";
        #[cfg(windows)]
        let show = "echo [%CARGO_MANIFEST_DIR%]\r\n";
        assert!(env::var_os("CARGO_MANIFEST_DIR").is_some());
        let text = import(&dir, show, "x").convert(LIMITS).unwrap().unwrap();
        assert_eq!(text, "[]\n");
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
        let error = |code: i32| {
            let import = import(&dir, &format!("echo Text\nexit {code}\n"), "x");
            import.convert(LIMITS).unwrap_err()
        };
        assert!(matches!(error(EXIT_UNSUPPORTED), ConvertError::Unsupported));
        assert!(matches!(error(EXIT_MEMORY), ConvertError::Memory));
        assert!(matches!(error(1), ConvertError::Failed));
    }

    #[test]
    fn reports_missing_file_and_program() {
        let dir = TestDir::new("convert-missing");
        let mut import = import(&dir, script::COPY_INPUT, "x");
        // Eine fehlende .cmd-Datei würde unter Windows erst `cmd.exe` melden, nicht der Start.
        import.program.python = dir.file(&format!("fehlt{}", env::consts::EXE_SUFFIX));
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
        let program = Program::in_folder(&dir.file(FOLDER));
        fs::create_dir_all(program.python.parent().unwrap()).unwrap();
        fs::write(&program.python, "").unwrap();
        assert!(!program.is_complete());
        fs::write(&program.script, "").unwrap();
        let resources = dir.file(FOLDER).parent().unwrap().to_path_buf();
        assert_eq!(find_program(&resources).unwrap(), program);
    }

    /// Der echte Konverter, auf Wunsch der aus einer installierten App:
    /// `CONVERTER_DIR=<Ordner> cargo test -- --ignored`
    fn real_program() -> Program {
        let folder = env::var_os("CONVERTER_DIR").map_or_else(project_folder, PathBuf::from);
        Program::in_folder(&folder)
    }

    fn fixture(extension: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/probe")
            .with_extension(extension)
    }

    #[test]
    #[ignore = "braucht den Ordner aus scripts/converter/build.mjs"]
    fn converts_all_formats_with_the_real_converter() {
        let program = real_program();
        assert_eq!(version(&program).unwrap(), "0.1.10");
        for extension in EXTENSIONS {
            let import = Import::new(program.clone(), fixture(extension)).unwrap();
            let text = import.convert(LIMITS).unwrap().unwrap();
            assert!(text.contains("Grüße aus Köln"), "{extension}: {text}");
        }
    }

    #[test]
    #[ignore = "braucht den Ordner aus scripts/converter/build.mjs"]
    fn rejects_disguised_files_with_the_real_converter() {
        let dir = TestDir::new("convert-disguised");
        let convert = |name: &str, content: &[u8]| {
            let path = dir.file(name);
            fs::write(&path, content).unwrap();
            let import = Import::new(real_program(), path).unwrap();
            import.convert(LIMITS)
        };
        let word = fs::read(fixture("docx")).unwrap();
        let image = include_bytes!("../icons/32x32.png");
        for (name, content) in [
            ("seite.docx", b"<html><body>Text</body></html>".as_slice()),
            ("tabelle.xlsx", b"a,b\n1,2\n"),
            ("bild.pptx", image),
            ("text.pdf", b"Text"),
            ("word.xlsx", &word),
        ] {
            let result = convert(name, content);
            assert!(matches!(result, Err(ConvertError::Unsupported)), "{name}");
        }
        // Bei beschädigten Dateien wäre der Hinweis auf ein falsches Format irreführend.
        let damaged = convert("kaputt.docx", &word[..word.len() / 2]);
        assert!(matches!(damaged, Err(ConvertError::Failed)));
    }

    #[test]
    #[ignore = "braucht den Ordner aus scripts/converter/build.mjs"]
    fn stops_the_real_converter_at_the_memory_limit() {
        let import = Import::new(real_program(), fixture("docx")).unwrap();
        let limits = Limits {
            memory: 50 * 1024 * 1024,
            ..LIMITS
        };
        let result = import.convert(limits);
        #[cfg(not(windows))]
        assert!(matches!(result, Err(ConvertError::Memory)));
        // Dort kann eine Bibliothek schon beim Laden scheitern, bevor Python den Grund kennt.
        #[cfg(windows)]
        assert!(matches!(
            result,
            Err(ConvertError::Memory | ConvertError::Failed)
        ));
    }
}
