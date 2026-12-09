//! The log file as seen by Settings > Logs (Plumed fork, written with Claude
//! Code): read it in pieces as it grows, clear it, export it, open it.

use crate::utils::log_watchdog::reset_log_file;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};

/// At most this much of the end of the file is read at once (the watchdog
/// keeps the file around 1 MB anyway).
const MAX_READ: u64 = 1024 * 1024;

/// The log file the log plugin writes for the GUI (`TargetKind::LogDir`
/// without a file name: `<app log dir>/<package name>.log`).
pub fn log_file_path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_log_dir()
        .map_err(|e| format!("cannot resolve the log directory: {}", e))?;
    Ok(dir.join(format!("{}.log", app.package_info().name)))
}

/// New complete lines of the log file since `offset`.
#[derive(Debug, Serialize, PartialEq)]
pub struct LogChunk {
    /// Whole lines only: a line still being written waits for the next read.
    pub text: String,
    /// Where the next read starts.
    pub next_offset: u64,
    /// The file shrank below `offset` (cleared or reset by the watchdog):
    /// `text` restarts from its new content, drop what was shown.
    pub reset: bool,
}

/// Reads the lines added since `offset`, or the end of the file (at most
/// `MAX_READ`, from a line start) when `offset` is `None` or past the end.
pub fn read_since(path: &Path, offset: Option<u64>) -> io::Result<LogChunk> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(LogChunk {
                text: String::new(),
                next_offset: 0,
                reset: offset.is_some_and(|o| o > 0),
            })
        }
        Err(e) => return Err(e),
    };
    let len = file.metadata()?.len();
    let reset = offset.is_some_and(|o| o > len);
    let (start, from_line_start) = match offset {
        Some(o) if o <= len => (o, true),
        _ => {
            let start = len.saturating_sub(MAX_READ);
            (start, start == 0)
        }
    };
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(len - start).read_to_end(&mut bytes)?;

    let skipped = match from_line_start {
        true => 0,
        false => bytes
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |i| i + 1),
    };
    let end = bytes
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(skipped, |i| (i + 1).max(skipped));
    Ok(LogChunk {
        text: String::from_utf8_lossy(&bytes[skipped..end]).into_owned(),
        next_offset: start + end as u64,
        reset,
    })
}

/// Empties the log file; the logger keeps appending to it.
pub fn clear(path: &Path) -> io::Result<()> {
    match reset_log_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Copies the log file to `to`.
pub fn export(path: &Path, to: &Path) -> io::Result<()> {
    fs::copy(path, to).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_log(name: &str, content: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "plumed-log-viewer-{}-{}.log",
            std::process::id(),
            name
        ));
        fs::write(&path, content).expect("write the test log");
        path
    }

    #[test]
    fn reads_whole_lines_and_continues_from_the_offset() {
        let path = temp_log("continue", "a\nb\npartial");
        let first = read_since(&path, None).unwrap();
        assert_eq!(
            first,
            LogChunk {
                text: "a\nb\n".into(),
                next_offset: 4,
                reset: false
            }
        );

        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b" line\nc\n").unwrap();
        let next = read_since(&path, Some(first.next_offset)).unwrap();
        assert_eq!(
            next,
            LogChunk {
                text: "partial line\nc\n".into(),
                next_offset: 19,
                reset: false
            }
        );

        let nothing = read_since(&path, Some(next.next_offset)).unwrap();
        assert_eq!(nothing.text, "");
        assert_eq!(nothing.next_offset, 19);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_cleared_file_is_read_again_from_its_start() {
        let path = temp_log("cleared", "old line\n");
        let first = read_since(&path, None).unwrap();
        clear(&path).unwrap();
        fs::write(&path, "new\n").unwrap();
        let after = read_since(&path, Some(first.next_offset + 10)).unwrap();
        assert_eq!(
            after,
            LogChunk {
                text: "new\n".into(),
                next_offset: 4,
                reset: true
            }
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_big_file_is_read_from_a_line_start_near_its_end() {
        let line = "x".repeat(99) + "\n";
        let path = temp_log("big", &line.repeat(20_000));
        let chunk = read_since(&path, None).unwrap();
        assert!(chunk.text.len() as u64 <= MAX_READ);
        assert!(chunk.text.starts_with('x') && chunk.text.lines().all(|l| l.len() == 99));
        assert_eq!(chunk.next_offset, 2_000_000);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_missing_file_reads_as_empty() {
        let path = std::env::temp_dir().join("plumed-log-viewer-missing-file.log");
        assert_eq!(read_since(&path, None).unwrap().text, "");
        assert!(read_since(&path, Some(5)).unwrap().reset);
        assert!(clear(&path).is_ok());
    }
}
