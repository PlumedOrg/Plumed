use log::{error, warn};
use tauri::{AppHandle, Manager};

use crate::audio::record_audio;
use crate::cli::types::CliCommand;
use crate::shortcuts::shortcuts::{
    force_cancel_recording, has_cancellable_work, spawn_paste_last_transcript,
    toggle_recording_action,
};
use crate::shortcuts::types::{RecordingSource, ShortcutState};

/// Reuses the same backend toggle path as internal shortcuts (cooldown,
/// focus capture, ShortcutState toggling, UI flow) to guarantee parity.
pub fn dispatch(app: &AppHandle, cmd: &CliCommand) {
    // CLI invocations always toggle: a single OS-level shortcut event cannot
    // express press/release, so PushToTalk is not supported from the CLI.
    match cmd {
        CliCommand::Transcription => cli_toggle_recording(app),
        CliCommand::PasteLast => spawn_paste_last_transcript(app),
        CliCommand::Cancel => cancel(app),
        CliCommand::Quit => app.exit(0),
        CliCommand::Import { .. } => {
            error!("cli_dispatch::dispatch called with Import; handled separately");
        }
        CliCommand::Transcribe { .. } => {
            error!("cli_dispatch::dispatch called with Transcribe; handled separately");
        }
        CliCommand::Serve { .. } => {
            warn!("cli_dispatch::dispatch called with Serve; handled separately");
        }
    }
}

fn cli_toggle_recording(app: &AppHandle) {
    let shortcut_state = app.state::<ShortcutState>();
    let app_for_fn = app.clone();
    toggle_recording_action(
        app,
        RecordingSource::Standard,
        shortcut_state.inner(),
        move || {
            record_audio(&app_for_fn);
        },
    );
}

fn cancel(app: &AppHandle) {
    if has_cancellable_work(app) {
        force_cancel_recording(app);
    }
}
