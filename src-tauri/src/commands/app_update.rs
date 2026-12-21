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

/// Why the automatic update checks failed, once per launch.
#[command]
pub fn take_update_check_failure() -> Option<crate::daily_checks::CheckFailure> {
    crate::daily_checks::take_failure()
}

/// "Skip this version" in the update popup.
#[command]
pub fn skip_app_update_version(app: AppHandle, version: String) -> Result<(), String> {
    app_update::skip_version(&app, &version)
}

/// Installs the update the last check found, sending the download percent.
#[command]
pub async fn install_app_update(app: AppHandle, on_progress: Channel<u8>) -> Result<(), String> {
    app_update::install(&app, |percent| {
        if let Err(e) = on_progress.send(percent) {
            log::warn!("Failed to send update progress: {e}");
        }
    })
    .await
}

/// "Offline update": installs the installer the user downloaded with a
/// browser, checked against its picked `.sig` (or the last check's
/// signature) unless `skip_signature` (see `app_update::offline`).
#[command]
pub async fn install_app_update_offline(
    app: AppHandle,
    installer: PathBuf,
    signature: Option<PathBuf>,
    skip_signature: bool,
) -> Result<(), app_update::OfflineInstallError> {
    app_update::install_offline(&app, installer, signature, skip_signature).await
}
