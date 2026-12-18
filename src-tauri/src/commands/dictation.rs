//! Plumed fork (written with Claude Code): dictation from the Accueil page,
//! for those who prefer a button to the keyboard shortcut. Plumed has the
//! focus then, so the text is copied instead of pasted.

use crate::shortcuts::shortcuts::{is_recording_idle, toggle_recording_action};
use crate::shortcuts::types::{RecordingSource, ShortcutState};
use std::path::PathBuf;
use tauri::{command, AppHandle, Manager};

/// Starts or stops a dictation, like the toggle shortcut.
#[command]
pub fn toggle_dictation_from_app(app: AppHandle) {
    let shortcut_state = app.state::<ShortcutState>();
    let app_for_fn = app.clone();
    toggle_recording_action(
        &app,
        RecordingSource::Standard,
        shortcut_state.inner(),
        move || crate::audio::record_audio_with(&app_for_fn, true),
    );
}

#[command]
pub fn is_dictation_recording() -> bool {
    !is_recording_idle()
}

/// Error of `transcribe_audio_file` during a meeting, matched by the frontend.
pub const MEETING_BUSY: &str = "meeting-busy";
/// Error of `transcribe_audio_file` while an update is being installed.
pub const UPDATE_INSTALLING: &str = "update-installing";

/// Transcribes an audio file like a dictation (corrections, history) and
/// copies the text. Returns the text.
#[command]
pub async fn transcribe_audio_file(app: AppHandle, path: PathBuf) -> Result<String, String> {
    // Plumed fork (written with Claude Code): the meeting holds the model
    if app
        .state::<crate::meeting::state::MeetingState>()
        .refuses(&app, "File transcription")
    {
        return Err(MEETING_BUSY.to_string());
    }
    let Some(work) = crate::app_update::quiet::begin_work(&app, "File transcription") else {
        return Err(UPDATE_INSTALLING.to_string());
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _work = work;
        let text = crate::audio::pipeline::transcribe_file_as_dictation(&app, &path)
            .map_err(|e| format!("{e:#}"))?;
        if !text.is_empty() {
            crate::clipboard::copy_to_clipboard(&text, &app)?;
        }
        Ok(text)
    })
    .await
    .map_err(|e| e.to_string())?
}
