//! What the model commands do with the app (Plumed fork, written with Claude
//! Code): one speech model download at a time (the Réunion models download
//! alongside it, see `downloads`), the active choice, and reloading the
//! engine when the model in use changes.

use super::admin_model;
use super::catalog::{self, Variant};
use super::download::DownloadError;
use super::downloads;
use super::memory;
use super::offline::{self, OfflineInstallError};
use super::store::{self, Source};
use super::Model;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Emitter, Manager};

/// The installed or active model changed (download, switch, delete, damage).
const CHANGED_EVENT: &str = "model-status-changed";

/// One catalog variant as the UI lists it.
#[derive(Debug, Serialize)]
pub struct VariantStatus {
    pub id: &'static str,
    pub family: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub size: u64,
    pub available: bool,
    pub experimental: bool,
    /// Installed with this source (cheap check).
    pub installed: Option<Source>,
    /// Bytes already on disk (a download to resume).
    pub downloaded: u64,
}

#[derive(Debug, Serialize)]
pub struct ModelStatus {
    /// The variant in use, installed.
    pub active: Option<&'static str>,
    /// No download needed: the development fallback model is in use.
    pub dev: bool,
    /// The variant being downloaded.
    pub downloading: Option<&'static str>,
    /// The variant to preselect, lighter on a machine with little RAM.
    pub recommended: &'static str,
    pub variants: Vec<VariantStatus>,
    /// The administrator imposes the model folder (`policy.json`
    /// `model_folder`): no choice, download or deletion.
    pub admin: bool,
}

/// The speech model being downloaded (cancelled through `downloads`).
static RUNNING: Mutex<Option<&'static str>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<&'static str>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn model(app: &AppHandle) -> Arc<Model> {
    app.state::<Arc<Model>>().inner().clone()
}

fn root(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    model(app).models_root().map_err(|e| e.to_string())
}

pub fn status(app: &AppHandle) -> ModelStatus {
    let model = model(app);
    let root = model.models_root().ok();
    let variants = catalog::VARIANTS
        .iter()
        .map(|v| variant_status(root.as_deref(), v))
        .collect();
    ModelStatus {
        active: model.active_variant().map(|v| v.id),
        dev: model.is_dev(),
        downloading: *running(),
        recommended: catalog::recommended(memory::total_memory()).id,
        variants,
        admin: admin_model::is_imposed(),
    }
}

fn variant_status(root: Option<&std::path::Path>, v: &'static Variant) -> VariantStatus {
    VariantStatus {
        id: v.id,
        family: v.family.name,
        name: v.name,
        summary: v.summary,
        size: v.total_size(),
        available: v.available,
        experimental: v.experimental,
        installed: root.and_then(|r| store::installed_source(r, v)),
        downloaded: root.map_or(0, |r| store::bytes_on_disk(r, v)),
    }
}

/// Refuses to change the speech model while the administrator imposes it.
/// The UI disables these actions already; this is the backend's lock.
fn unless_imposed() -> Result<(), String> {
    match admin_model::is_imposed() {
        true => Err(crate::admin::policy::LOCKED.to_owned()),
        false => Ok(()),
    }
}

fn find(id: &str) -> Result<&'static Variant, String> {
    catalog::find(id).ok_or_else(|| format!("Unknown model {id}"))
}

/// Downloads `id`, then makes it the model in use.
pub async fn download(app: &AppHandle, id: &str) -> Result<ModelStatus, DownloadError> {
    unless_imposed().map_err(|detail| DownloadError::Io { detail })?;
    let variant = catalog::find(id).ok_or(DownloadError::Unavailable)?;
    let root = root(app).map_err(|detail| DownloadError::Io { detail })?;
    fetch(app, &root, variant).await?;
    activate(app, &root, variant)
        .await
        .map_err(|detail| DownloadError::Io { detail })?;
    if let Err(e) = store::remove_stale(&root) {
        log::warn!("Could not remove old models: {e}");
    }
    Ok(status(app))
}

/// Downloads the speech model `variant` into `root`, one at a time.
async fn fetch(
    app: &AppHandle,
    root: &std::path::Path,
    variant: &'static Variant,
) -> Result<(), DownloadError> {
    {
        let mut running = running();
        if running.is_some() {
            return Err(DownloadError::Busy);
        }
        *running = Some(variant.id);
    }
    let result = downloads::run(app, root, variant).await;
    *running() = None;
    result.map(|_| ())
}

/// An auxiliary model (see `catalog::AUXILIARY`) as the UI shows it.
pub fn auxiliary_status(app: &AppHandle, variant: &'static Variant) -> VariantStatus {
    variant_status(root(app).ok().as_deref(), variant)
}

/// The folder of an installed auxiliary model.
pub fn auxiliary_dir(app: &AppHandle, variant: &'static Variant) -> Option<PathBuf> {
    let root = root(app).ok()?;
    store::installed_source(&root, variant).map(|_| store::variant_dir(&root, variant))
}

/// One auxiliary download at a time: the startup prefetch, then the Réunion
/// page's own button waits for it instead of writing the same files.
static AUXILIARY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Downloads the missing auxiliary models from startup, so the Réunion page
/// is ready when opened. Shown in the download dialog like every download,
/// but not under the speech model's one-download lock, so both run in
/// parallel. A failure or a cancel is only logged; the page offers the
/// download again.
pub fn prefetch_auxiliary(app: &AppHandle) {
    let Ok(root) = root(app) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = AUXILIARY_LOCK.lock().await;
        for variant in catalog::AUXILIARY {
            if store::installed_source(&root, variant).is_some() {
                continue;
            }
            match downloads::run(&app, &root, variant).await {
                Ok(_) => log::info!("Downloaded the {} model at startup", variant.id),
                Err(e) => log::warn!("Startup download of {} failed: {e:?}", variant.id),
            }
        }
    });
}

/// Downloads an auxiliary model, unless the prefetch got it meanwhile; the
/// speech model in use is unchanged, and a speech download may run meanwhile.
pub async fn download_auxiliary(
    app: &AppHandle,
    variant: &'static Variant,
) -> Result<VariantStatus, DownloadError> {
    let root = root(app).map_err(|detail| DownloadError::Io { detail })?;
    let _guard = AUXILIARY_LOCK.lock().await;
    if store::installed_source(&root, variant).is_none() {
        downloads::run(app, &root, variant).await?;
    }
    Ok(variant_status(Some(&root), variant))
}

/// Installs `id` (a speech or Réunion model) from files the user downloaded
/// with a browser (see `offline`). A speech model becomes the model in use,
/// like after a download.
pub async fn install_offline(
    app: &AppHandle,
    id: &str,
    paths: Vec<PathBuf>,
) -> Result<(), OfflineInstallError> {
    let variant = catalog::all_variants()
        .find(|v| v.id == id && v.available)
        .ok_or(OfflineInstallError::Unavailable)?;
    if catalog::find(variant.id).is_some() {
        unless_imposed().map_err(|detail| OfflineInstallError::Io { detail })?;
    }
    if downloads::is_running(variant.id) {
        return Err(OfflineInstallError::Busy);
    }
    let root = root(app).map_err(|detail| OfflineInstallError::Io { detail })?;
    // Hashing hundreds of MB: off the async runtime.
    let installed_root = root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        offline::install_picked(&installed_root, variant, &paths)
    })
    .await
    .map_err(|e| OfflineInstallError::Io {
        detail: e.to_string(),
    })??;
    match catalog::find(variant.id) {
        Some(speech) => activate(app, &root, speech)
            .await
            .map_err(|detail| OfflineInstallError::Io { detail }),
        None => {
            let _ = app.emit(CHANGED_EVENT, ());
            Ok(())
        }
    }
}

/// Makes the installed `id` the model in use.
pub async fn set_active(app: &AppHandle, id: &str) -> Result<ModelStatus, String> {
    unless_imposed()?;
    let variant = find(id)?;
    let root = root(app)?;
    if store::installed_source(&root, variant).is_none() {
        return Err(format!("{id} is not downloaded"));
    }
    activate(app, &root, variant).await?;
    Ok(status(app))
}

async fn activate(
    app: &AppHandle,
    root: &std::path::Path,
    variant: &Variant,
) -> Result<(), String> {
    store::set_active(root, variant).map_err(|e| e.to_string())?;
    reload_engine(app).await
}

/// Drops the loaded engine and loads the model now in use, if any.
async fn reload_engine(app: &AppHandle) -> Result<(), String> {
    let app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::audio::unload_engine(&app);
        let loaded = match model(&app).is_available() {
            true => crate::audio::preload_engine(&app).map_err(|e| e.to_string()),
            false => Ok(()),
        };
        let _ = app.emit(CHANGED_EVENT, ());
        loaded
    })
    .await;
    result.map_err(|e| e.to_string())?
}

/// Deletes the files of `id` (installed or partly downloaded).
pub async fn delete(app: &AppHandle, id: &str) -> Result<ModelStatus, String> {
    unless_imposed()?;
    let variant = find(id)?;
    if downloads::is_running(variant.id) {
        return Err("This model is being downloaded".to_owned());
    }
    let root = root(app)?;
    let was_active = model(app)
        .active_variant()
        .is_some_and(|a| a.id == variant.id);
    store::delete(&root, variant).map_err(|e| e.to_string())?;
    match was_active {
        true => reload_engine(app).await?,
        false => {
            let _ = app.emit(CHANGED_EVENT, ());
        }
    }
    Ok(status(app))
}

/// At launch, after the engine failed to load an installed model: a full
/// check, so a damaged model leads to the download dialog. Never on the
/// administrator's folder: the check deletes damaged files, and that folder
/// is the administrator's to fix.
pub fn check_after_load_failure(app: &AppHandle) {
    if admin_model::is_imposed() {
        log::warn!("The administrator's model folder did not load");
        return;
    }
    let model = model(app);
    let (Some(variant), Ok(root)) = (model.active_variant(), model.models_root()) else {
        return;
    };
    match store::verify(&root, variant) {
        Ok(true) => log::warn!("The model {} is intact but did not load", variant.id),
        Ok(false) => {
            log::warn!("The model {} was damaged and is no longer used", variant.id);
            let _ = app.emit(CHANGED_EVENT, ());
        }
        Err(e) => log::warn!("Could not check the model {}: {e}", variant.id),
    }
}
