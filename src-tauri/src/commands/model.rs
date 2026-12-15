use crate::model::download::DownloadError;
use crate::model::downloads;
use crate::model::manager::{self, ModelStatus};
use crate::model::offline::{self, OfflineInstallError};
use crate::model::Model;
use std::sync::Arc;
use tauri::{command, AppHandle, State};

#[command]
pub fn is_model_available(model: State<Arc<Model>>) -> bool {
    model.is_available()
}

#[command]
pub fn get_model_path(model: State<Arc<Model>>) -> Result<String, String> {
    let path = model.get_model_path().map_err(|e| format!("{:#}", e))?;

    Ok(path.to_string_lossy().to_string())
}

// Plumed fork (written with Claude Code): the downloadable models.

/// Off the main thread: with an administrator's model folder, the first call
/// may wait for its files to be hashed (a few seconds, `admin_model`).
#[command(async)]
pub fn get_model_status(app: AppHandle) -> ModelStatus {
    manager::status(&app)
}

#[command]
pub async fn download_model(app: AppHandle, variant: String) -> Result<ModelStatus, DownloadError> {
    manager::download(&app, &variant).await
}

/// Every model download running now (speech and Réunion models).
#[command]
pub fn get_model_downloads() -> Vec<downloads::Running> {
    downloads::list()
}

#[command]
pub fn cancel_model_download(variant: String) {
    downloads::cancel(&variant);
}

#[command]
pub async fn set_active_model(app: AppHandle, variant: String) -> Result<ModelStatus, String> {
    manager::set_active(&app, &variant).await
}

#[command]
pub async fn delete_model(app: AppHandle, variant: String) -> Result<ModelStatus, String> {
    manager::delete(&app, &variant).await
}

/// The models of the Réunion page (`catalog::AUXILIARY`: diarization and
/// voices), downloaded on first use.
#[command]
pub fn get_meeting_models_status(app: AppHandle) -> Vec<manager::VariantStatus> {
    crate::model::catalog::AUXILIARY
        .iter()
        .map(|variant| manager::auxiliary_status(&app, variant))
        .collect()
}

/// Downloads one of the Réunion models, then returns them all.
#[command]
pub async fn download_meeting_model(
    app: AppHandle,
    variant: String,
) -> Result<Vec<manager::VariantStatus>, DownloadError> {
    let found = crate::model::catalog::AUXILIARY
        .iter()
        .find(|v| v.id == variant)
        .ok_or(DownloadError::Unavailable)?;
    manager::download_auxiliary(&app, found).await?;
    Ok(get_meeting_models_status(app))
}

/// Hugging Face links downloading each file of `variant` (speech or Réunion
/// model) in the browser, for an offline install.
#[command]
pub fn get_model_download_links(variant: String) -> Vec<String> {
    crate::model::catalog::all_variants()
        .find(|v| v.id == variant)
        .map(offline::download_links)
        .unwrap_or_default()
}

/// Installs `variant` from the files the user downloaded and picked.
#[command]
pub async fn install_model_offline(
    app: AppHandle,
    variant: String,
    paths: Vec<std::path::PathBuf>,
) -> Result<(), OfflineInstallError> {
    manager::install_offline(&app, &variant, paths).await
}
