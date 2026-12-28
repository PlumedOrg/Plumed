//! Settings > Logs (Plumed fork, see `log_viewer`). Written with Claude Code.

use crate::log_viewer::{self, LogChunk};
use crate::utils::picked_path::{ensure_picked, scope_allows};
use log::info;
use std::path::Path;
use tauri::{command, AppHandle, Window};
use tauri_plugin_opener::OpenerExt;

/// The lines added to the log file since `offset` (its end when `None`).
#[command]
pub fn read_log(app: AppHandle, offset: Option<u64>) -> Result<LogChunk, String> {
    log_viewer::read_since(&log_viewer::log_file_path(&app)?, offset).map_err(|e| e.to_string())
}

#[command]
pub fn clear_log(app: AppHandle) -> Result<(), String> {
    log_viewer::clear(&log_viewer::log_file_path(&app)?).map_err(|e| e.to_string())?;
    info!("Log file cleared from Settings > Logs");
    Ok(())
}

#[command]
pub fn export_log(app: AppHandle, window: Window, file_path: String) -> Result<(), String> {
    let source = log_viewer::log_file_path(&app)?;
    export_log_impl(&source, &file_path, |path| scope_allows(&window, path))
}

/// The export, with the picked-path check injected so tests can play both sides.
fn export_log_impl(
    source: &Path,
    file_path: &str,
    is_picked: impl Fn(&Path) -> bool,
) -> Result<(), String> {
    ensure_picked(file_path, is_picked)?;
    log_viewer::export(source, Path::new(file_path)).map_err(|e| e.to_string())
}

/// Opens the log file in the system's default app for text files.
#[command]
pub fn open_log_file(app: AppHandle) -> Result<(), String> {
    let path = log_viewer::log_file_path(&app)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_file(name: &str, content: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("plumed-logs-command-{}-{name}", std::process::id()));
        fs::write(&path, content).expect("write the test file");
        path
    }

    #[test]
    fn test_export_log_refuses_an_unpicked_path() {
        let source = temp_file("source-refused.log", "log line\n");
        let dest = std::env::temp_dir().join(format!(
            "plumed-logs-command-{}-refused.log",
            std::process::id()
        ));
        let _ = fs::remove_file(&dest);

        let result = export_log_impl(&source, dest.to_str().expect("utf-8 temp path"), |_| false);
        assert!(result.is_err());
        assert!(!dest.exists(), "an unpicked path must not be written");

        let _ = fs::remove_file(&source);
    }

    #[test]
    fn test_export_log_copies_to_a_picked_path() {
        let source = temp_file("source-picked.log", "log line\n");
        let dest = std::env::temp_dir().join(format!(
            "plumed-logs-command-{}-picked.log",
            std::process::id()
        ));
        let _ = fs::remove_file(&dest);

        let result = export_log_impl(&source, dest.to_str().expect("utf-8 temp path"), |_| true);
        assert!(result.is_ok());
        assert_eq!(
            fs::read_to_string(&dest).expect("read the export"),
            "log line\n"
        );

        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&dest);
    }
}
