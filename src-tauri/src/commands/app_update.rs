//! App updates (Plumed fork, see `app_update`). Written with Claude Code.

use crate::app_update::{self, UpdateChannel, UpdateOffer};
use std::path::PathBuf;
use tauri::ipc::Channel;
use tauri::{command, AppHandle};

/// Saves the channel (Settings > Online, and the startup wizard).
#[command]
pub fn set_app_update_channel(app: AppHandle, channel: UpdateChannel) -> Result<(), String> {
    app_update::set_channel(&app, channel)
}

/// The newer version on the user's channel, if any. An automatic check
/// (`manual` false, after a channel change) does nothing when updates are
/// disabled.
#[command]
pub async fn check_app_update(app: AppHandle, manual: bool) -> Result<Option<UpdateOffer>, String> {
    app_update::check(&app, manual).await
}

/// The update found by the last check (`daily_checks` runs the automatic ones).
#[command]
pub fn get_app_update_offer(app: AppHandle) -> Option<UpdateOffer> {
    app_update::pending_offer(&app)
}

/// "Skip this version" in the update popup.
#[command]
pub fn skip_app_update_version(app: AppHandle, version: String) -> Result<(), String> {
    app_update::skip_version(&app, &version)
}

/// Installs the update the last check found, sending the download percent.
#[command]
pub async fn install_app_update(on_progress: Channel<u8>) -> Result<(), String> {
    app_update::install(|percent| {
        if let Err(e) = on_progress.send(percent) {
            log::warn!("Failed to send update progress: {e}");
        }
    })
    .await
}

/// "Offline update": installs the offered update from the installer the user
/// downloaded with a browser, once its signature matches `latest.json`.
/// Off the main thread: the installer weighs tens of megabytes.
#[command]
pub async fn install_app_update_offline(
    app: AppHandle,
    path: PathBuf,
) -> Result<(), app_update::OfflineInstallError> {
    tauri::async_runtime::spawn_blocking(move || app_update::install_from_file(&app, &path))
        .await
        .map_err(|e| app_update::OfflineInstallError::Install {
            detail: e.to_string(),
        })?
}
