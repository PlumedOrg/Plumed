//! Plumed fork (written with Claude Code): Tauri commands of the Réunion page.
//! Loading the diarization model and waiting for a previous recording block,
//! so they run off the main thread.

use crate::meeting::backup::Found;
use crate::meeting::state::{MeetingSnapshot, MeetingState};
use std::path::PathBuf;
use tauri::{command, AppHandle, Manager};

/// Plumed fork: an administrator's policy can hide the Réunion page, then no
/// meeting starts.
fn meeting_allowed() -> Result<(), String> {
    use crate::admin::policy::{current, Page, LOCKED};
    match current().hides(Page::Meeting) {
        true => Err(LOCKED.to_string()),
        false => Ok(()),
    }
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &MeetingState) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || f(&app, &app.state::<MeetingState>()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

#[command]
/// With `system_audio`, what the computer plays is mixed into the microphone.
pub async fn meeting_start_mic(app: AppHandle, system_audio: bool) -> Result<(), String> {
    meeting_allowed()?;
    blocking(app, move |app, state| state.start_mic(app, system_audio)).await
}

#[command]
/// Returns the file duration in seconds, when known.
pub async fn meeting_start_file(app: AppHandle, path: PathBuf) -> Result<Option<f64>, String> {
    meeting_allowed()?;
    blocking(app, move |app, state| state.start_file(app, &path)).await
}

#[command]
pub async fn meeting_stop(app: AppHandle) -> Result<(), String> {
    blocking(app, |_, state| {
        state.stop();
        Ok(())
    })
    .await
}

#[command]
pub async fn meeting_reset(app: AppHandle) -> Result<(), String> {
    blocking(app, |app, state| {
        state.reset(app);
        Ok(())
    })
    .await
}

/// A meeting backup left by a previous run, if any.
#[command]
pub fn meeting_backup_find(app: AppHandle) -> Option<Found> {
    meeting_allowed().ok()?;
    crate::meeting::backup::find(&app)
}

/// Continues the backed up meeting. Returns the duration of its audio when
/// it is transcribed again (no transcript was saved).
#[command]
pub async fn meeting_backup_resume(app: AppHandle) -> Result<Option<f64>, String> {
    meeting_allowed()?;
    blocking(app, |app, state| state.resume_backup(app)).await
}

#[command]
pub fn meeting_backup_delete(app: AppHandle) {
    crate::meeting::backup::delete(&app);
}

/// Cheap check for the sidebar (no transcript copied).
#[command]
pub fn meeting_is_running(app: AppHandle) -> bool {
    app.state::<MeetingState>().is_running()
}

#[command]
pub async fn meeting_snapshot(app: AppHandle) -> Result<MeetingSnapshot, String> {
    blocking(app, |app, state| Ok(state.snapshot(app))).await
}

/// PhoneMic recordings go to the meeting (instead of being pasted) until
/// `meeting_stop`.
#[command]
pub async fn meeting_start_phone(app: AppHandle) -> Result<(), String> {
    meeting_allowed()?;
    blocking(app, |app, state| state.start_phone(app)).await
}
