"""Wandelt eine Datei von der Standardeingabe nach Markdown um.

Aufruf durch `src-tauri/src/convert.rs`:
    convert.py <Endung> <Speichergrenze in Byte>
    convert.py --version

Anders als `python -m markitdown` ist nur der Konverter aktiv, der zur Endung gehört. Sonst würde
MarkItDown auch getarnte Dateien anderer Formate annehmen und für Bilder ExifTool starten.
"""

import os
import sys
import threading
import time
import zipfile

# Stehen auch in `convert.rs`.
EXIT_UNSUPPORTED = 65
EXIT_MEMORY = 77

# Ordner im ZIP-Archiv, an dem das Format erkennbar ist.
OFFICE_FOLDERS = {".docx": "word/", ".pptx": "ppt/", ".xlsx": "xl/"}
ZIP_START = b"PK"
# Mit Kennwort geschützte Office-Dateien sind kein ZIP-Archiv, sondern beginnen so.
PROTECTED_START = bytes.fromhex("d0cf11e0a1b11ae1")
# So weit vorn suchen auch PDF-Programme nach der Kennung.
PDF_SEARCH_LENGTH = 1024

MEMORY_CHECK_SECONDS = 0.05


def limit_memory(limit):
    if sys.platform == "win32":
        limit_memory_windows(limit)
    else:
        # macOS setzt RLIMIT_AS nicht durch, deshalb überwacht sich der Prozess selbst.
        threading.Thread(target=watch_memory, args=(limit,), daemon=True).start()


def watch_memory(limit):
    import resource

    # macOS zählt in Byte, Linux in Kilobyte.
    unit = 1 if sys.platform == "darwin" else 1024
    while resource.getrusage(resource.RUSAGE_SELF).ru_maxrss * unit <= limit:
        time.sleep(MEMORY_CHECK_SECONDS)
    os._exit(EXIT_MEMORY)


def limit_memory_windows(limit):
    """Über der Grenze schlägt jede weitere Anforderung von Speicher fehl."""
    import ctypes
    from ctypes import wintypes

    class BasicLimits(ctypes.Structure):
        _fields_ = [
            ("PerProcessUserTimeLimit", wintypes.LARGE_INTEGER),
            ("PerJobUserTimeLimit", wintypes.LARGE_INTEGER),
            ("LimitFlags", wintypes.DWORD),
            ("MinimumWorkingSetSize", ctypes.c_size_t),
            ("MaximumWorkingSetSize", ctypes.c_size_t),
            ("ActiveProcessLimit", wintypes.DWORD),
            ("Affinity", ctypes.c_size_t),
            ("PriorityClass", wintypes.DWORD),
            ("SchedulingClass", wintypes.DWORD),
        ]

    class ExtendedLimits(ctypes.Structure):
        _fields_ = [
            ("BasicLimitInformation", BasicLimits),
            ("IoInfo", ctypes.c_ulonglong * 6),
            ("ProcessMemoryLimit", ctypes.c_size_t),
            ("JobMemoryLimit", ctypes.c_size_t),
            ("PeakProcessMemoryUsed", ctypes.c_size_t),
            ("PeakJobMemoryUsed", ctypes.c_size_t),
        ]

    job_object_extended_limit_information = 9
    job_object_limit_process_memory = 0x100

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.CreateJobObjectW.argtypes = [wintypes.LPVOID, wintypes.LPCWSTR]
    kernel32.CreateJobObjectW.restype = wintypes.HANDLE
    kernel32.SetInformationJobObject.argtypes = [
        wintypes.HANDLE,
        ctypes.c_int,
        wintypes.LPVOID,
        wintypes.DWORD,
    ]
    kernel32.GetCurrentProcess.restype = wintypes.HANDLE
    kernel32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]

    limits = ExtendedLimits()
    limits.BasicLimitInformation.LimitFlags = job_object_limit_process_memory
    limits.ProcessMemoryLimit = limit
    # Das Handle bleibt absichtlich bis zum Ende des Prozesses offen.
    job = kernel32.CreateJobObjectW(None, None)
    if (
        not job
        or not kernel32.SetInformationJobObject(
            job,
            job_object_extended_limit_information,
            ctypes.byref(limits),
            ctypes.sizeof(limits),
        )
        or not kernel32.AssignProcessToJobObject(job, kernel32.GetCurrentProcess())
    ):
        # Ohne Grenze wird nicht umgewandelt.
        raise ctypes.WinError(ctypes.get_last_error())


def has_expected_content(stream, extension):
    """Prüft, ob der Inhalt zur Endung passt.

    Beschädigte und geschützte Dateien gelten als passend, damit dafür die Meldung über
    unlesbare Dateien erscheint und nicht die über ein falsches Format.
    """
    start = stream.read(PDF_SEARCH_LENGTH)
    stream.seek(0)
    if extension == ".pdf":
        return b"%PDF-" in start
    if start.startswith(PROTECTED_START):
        return True
    if not start.startswith(ZIP_START):
        return False
    try:
        with zipfile.ZipFile(stream) as archive:
            names = archive.namelist()
    except zipfile.BadZipFile:
        return True
    finally:
        stream.seek(0)
    return any(name.startswith(OFFICE_FOLDERS[extension]) for name in names)


def convert(stream, extension):
    from markitdown import MarkItDown, StreamInfo
    from markitdown.converters import (
        DocxConverter,
        PdfConverter,
        PptxConverter,
        XlsxConverter,
    )

    converters = {
        ".docx": DocxConverter,
        ".pdf": PdfConverter,
        ".pptx": PptxConverter,
        ".xlsx": XlsxConverter,
    }
    markitdown = MarkItDown(enable_builtins=False, enable_plugins=False)
    markitdown.register_converter(converters[extension]())
    return markitdown.convert_stream(
        stream, stream_info=StreamInfo(extension=extension)
    ).markdown


def is_memory_error(error):
    """MarkItDown verpackt Fehler der Konverter in eine eigene Ausnahme."""
    attempts = getattr(error, "attempts", None) or []
    return isinstance(error, MemoryError) or any(
        attempt.exc_info and issubclass(attempt.exc_info[0], MemoryError)
        for attempt in attempts
    )


def main(arguments):
    if arguments == ["--version"]:
        from markitdown import __version__

        print(f"markitdown {__version__}")
        return 0

    extension, memory_limit = arguments
    limit_memory(int(memory_limit))
    stream = sys.stdin.buffer
    if not has_expected_content(stream, extension):
        return EXIT_UNSUPPORTED
    try:
        text = convert(stream, extension)
    except Exception as error:
        if is_memory_error(error):
            return EXIT_MEMORY
        raise
    sys.stdout.buffer.write(text.encode("utf-8", errors="replace"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
