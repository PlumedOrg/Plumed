use crate::history::{self, HistoryEntry};
use tauri::{command, AppHandle};

#[command]
pub fn get_recent_transcriptions(app: AppHandle) -> Result<Vec<HistoryEntry>, String> {
    history::get_recent_transcriptions(&app).map_err(|e| format!("{:#}", e))
}

/// Plumed fork: the decoding details kept with history entry `id`, if any.
#[command]
pub fn get_decoding_details(id: u64) -> Option<history::DictationDecoding> {
    history::decoding::get(id).map(|decoding| (*decoding).clone())
}

#[command]
pub fn clear_history(app: AppHandle) -> Result<(), String> {
    history::clear_history(&app).map_err(|e| format!("{:#}", e))
}

#[command]
pub fn set_persist_history(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::SavedHistory, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.persist_history = enabled;
    crate::settings::save_settings(&app, &s)?;
    if !enabled {
        let _ = history::clear_history(&app);
        let _ = history::purge_history_file(&app);
    }
    Ok(())
}
