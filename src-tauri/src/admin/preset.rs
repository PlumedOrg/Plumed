//! Plumed fork: administrator preset. A `.murmure` export placed in the
//! machine folder (`admin::machine_dir`) as `preset.murmure` is imported
//! (merge) at the first GUI launch of every user, then again only when the
//! file changes. Users can still change the settings afterwards; a locked
//! setting is the job of the policy file. An import never enables a network
//! feature (the export has no network setting), so a preset cannot either.

use super::admin::{machine_dir, read_trusted, report, AdminFileError};
use crate::cli::import::import_content;
use crate::cli::types::ImportStrategy;
use crate::settings;
use log::{info, Level};
use tauri::AppHandle;

pub const PRESET_FILE: &str = "preset.murmure";

/// SHA-256 (hex) identifying a version of the preset.
pub fn preset_hash(content: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, content.as_bytes());
    crate::utils::verified_file::hex_of(digest.as_ref())
}

/// The hash to apply, or `None` when this version was already applied.
pub fn hash_to_apply(content: &str, applied: &str) -> Option<String> {
    let hash = preset_hash(content);
    (hash != applied).then_some(hash)
}

/// The trusted preset of this computer, `Ok(None)` when there is none.
fn read() -> Result<Option<String>, AdminFileError> {
    match machine_dir() {
        Some(dir) => read_trusted(&dir.join(PRESET_FILE)),
        None => Ok(None),
    }
}

/// Whether the preset now in the machine folder is the one applied, shown in
/// Settings > General (a removed or ignored preset no longer counts).
pub fn is_applied(app: &AppHandle) -> bool {
    match read() {
        Ok(Some(content)) => {
            hash_to_apply(&content, &settings::load_settings(app).admin_preset_applied).is_none()
        }
        Ok(None) | Err(_) => false,
    }
}

/// Applies the preset if there is a new trusted one. Never fails the launch:
/// problems are logged.
pub fn apply(app: &AppHandle) {
    let content = match read() {
        Ok(Some(content)) => content,
        Ok(None) => return,
        Err(e) => {
            report(Level::Warn, format!("Administrator preset ignored: {e}"));
            return;
        }
    };
    let Some(hash) = hash_to_apply(&content, &settings::load_settings(app).admin_preset_applied)
    else {
        return;
    };
    match import_content(app, &content, &ImportStrategy::Merge) {
        Ok(summary) => info!("Administrator preset applied: {summary}"),
        Err(e) => {
            report(
                Level::Warn,
                format!("Administrator preset could not be applied: {e}"),
            );
            return;
        }
    }
    // Reloaded: the import saved the settings it changed.
    let mut s = settings::load_settings(app);
    s.admin_preset_applied = hash;
    if let Err(e) = settings::save_settings(app, &s) {
        report(
            Level::Warn,
            format!("Administrator preset applied but not recorded: {e}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_version_is_applied_once() {
        let first = hash_to_apply("{\"a\":1}", "").expect("never applied");
        assert_eq!(first.len(), 64);
        assert_eq!(hash_to_apply("{\"a\":1}", &first), None);
        assert!(hash_to_apply("{\"a\":2}", &first).is_some());
    }
}
