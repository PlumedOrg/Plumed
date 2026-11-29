//! Plumed: factory reset of the settings, from Settings > Import / export.
//! Written with Claude Code.

use crate::settings::{save_settings, AppSettings};
use log::{info, warn};
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Puts every setting back to its factory value and forgets the startup
/// answers (statistics, medical rules check, update channel), so the startup
/// wizard asks them again. With `include_lists`, also forgets the user's
/// formatting rules, dictionary words, changes to the medical lists, grammar
/// rules and text templates, the downloaded medical data, the history and the
/// home page statistics. The caller restarts the app afterwards, so every
/// module starts from the reset files.
pub async fn reset(app: &AppHandle, include_lists: bool) -> Result<(), String> {
    info!("Resetting the settings (lists included: {include_lists})");
    if include_lists {
        // Before the settings: clearing the history reads `persist_history`.
        crate::history::clear_history(app).map_err(|e| e.to_string())?;
        crate::stats::delete(app).map_err(|e| e.to_string())?;
        crate::formatting_rules::clear(app)?;
        crate::dictionary::store::clear(app)?;
        crate::medical::store::clear_all(app)?;
        // Fails only in builds without data updates, which download nothing.
        if let Err(e) = crate::medical::data_update::reset(app).await {
            warn!("Downloaded medical data not reset: {e}");
        }
    }
    crate::telemetry::forget(app)?;
    save_settings(app, &AppSettings::default())?;
    if let Err(e) = app.autolaunch().disable() {
        warn!("Could not turn off the start with the computer: {e}");
    }
    Ok(())
}
