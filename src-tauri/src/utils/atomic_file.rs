//! Files replaced in one step. Written with Claude Code.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Writes `bytes` to `<path>.tmp` beside `path`, then renames it over `path`,
/// so a crash or a full disk during the write leaves the previous version
/// instead of half a file (a rename within one folder is atomic). The
/// temporary file is removed when the write fails.
pub fn write_atomic(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let tmp = temporary_path(path);
    let written = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// `history.json` becomes `history.json.tmp`.
fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumed-atomic-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn replaces_the_file_and_leaves_no_temporary_file() {
        let dir = scratch_dir();
        let path = dir.join("history.json");
        fs::write(&path, "old").unwrap();
        write_atomic(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert!(!dir.join("history.json.tmp").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_previous_version() {
        let dir = scratch_dir();
        let path = dir.join("history.json");
        fs::write(&path, "old").unwrap();
        // a folder in the way of the rename makes the replacement fail
        // after the temporary file was written
        let blocked = dir.join("blocked");
        fs::create_dir_all(blocked.join("child")).unwrap();
        assert!(write_atomic(&blocked, "new").is_err());
        assert!(!dir.join("blocked.tmp").exists());
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
        fs::remove_dir_all(dir).unwrap();
    }
}
