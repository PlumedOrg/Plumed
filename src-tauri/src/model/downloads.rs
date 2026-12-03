//! The model downloads running now (Plumed fork, written with Claude Code),
//! for the dialog that blocks the app while any of them runs. Every model
//! download goes through `run` (speech models, the Réunion models, the startup
//! prefetch included), so nothing downloads unseen. Downloads of different
//! models run in parallel, each cancellable on its own.

use super::catalog::Variant;
use super::download::{self, DownloadError, Endpoints, Progress};
use super::store::Source;
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

/// Emitted with the whole list whenever a download starts, progresses or ends.
const EVENT: &str = "model-downloads";

/// One running download as the dialog shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Running {
    pub variant: &'static str,
    pub name: &'static str,
    /// Bytes.
    pub size: u64,
    /// None until the first bytes arrive.
    pub progress: Option<Progress>,
}

struct Entry {
    running: Running,
    cancel: watch::Sender<bool>,
}

static ACTIVE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn active() -> MutexGuard<'static, Vec<Entry>> {
    ACTIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn list() -> Vec<Running> {
    active().iter().map(|e| e.running.clone()).collect()
}

fn emit(app: &AppHandle) {
    let _ = app.emit(EVENT, list());
}

pub fn is_running(variant: &str) -> bool {
    active().iter().any(|e| e.running.variant == variant)
}

/// Stops the download of `variant`, if it runs (it fails with `Cancelled`).
pub fn cancel(variant: &str) {
    if let Some(entry) = active().iter().find(|e| e.running.variant == variant) {
        let _ = entry.cancel.send(true);
    }
}

/// Removes its download from the list when dropped, even when the download
/// future itself is dropped.
struct Listed<'a> {
    app: &'a AppHandle,
    variant: &'static str,
}

impl Drop for Listed<'_> {
    fn drop(&mut self) {
        {
            let mut active = active();
            if let Some(at) = active
                .iter()
                .position(|e| e.running.variant == self.variant)
            {
                active.remove(at);
            }
        }
        emit(self.app);
    }
}

/// Downloads `variant` into `root`, listed (with its progress) until it ends.
/// Callers make sure one variant is not downloaded twice at once.
pub async fn run(
    app: &AppHandle,
    root: &Path,
    variant: &'static Variant,
) -> Result<Source, DownloadError> {
    let (sender, cancel) = watch::channel(false);
    active().push(Entry {
        running: Running {
            variant: variant.id,
            name: variant.name,
            size: variant.total_size(),
            progress: None,
        },
        cancel: sender,
    });
    emit(app);
    let _listed = Listed {
        app,
        variant: variant.id,
    };
    download::download(root, variant, &Endpoints::public(), cancel, |p| {
        if let Some(entry) = active().iter_mut().find(|e| e.running.variant == p.variant) {
            entry.running.progress = Some(p);
        }
        emit(app);
    })
    .await
}
