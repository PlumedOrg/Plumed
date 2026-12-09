//! Settings > Logs (Plumed fork, see `log_viewer`). Written with Claude Code.

use crate::log_viewer::{self, LogChunk};
use log::info;
use std::path::Path;
use tauri::{command, AppHandle};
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
pub fn export_log(app: AppHandle, file_path: String) -> Result<(), String> {
    log_viewer::export(&log_viewer::log_file_path(&app)?, Path::new(&file_path))
        .map_err(|e| e.to_string())
}

/// Opens the log file in the system's default app for text files.
#[command]
pub fn open_log_file(app: AppHandle) -> Result<(), String> {
    let path = log_viewer::log_file_path(&app)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}
