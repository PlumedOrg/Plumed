//! Writes confined to files the user picked in a native dialog (Plumed fork,
//! written with Mistral Vibe). The dialog plugin records every path picked in
//! an open or save dialog in the fs scope (`allow_file` in tauri-plugin-dialog's
//! `commands.rs`), so a command can refuse any path the user did not pick this
//! session: a compromised frontend can then only overwrite files the user
//! actually chose. Drag & drop paths are recorded nowhere, so this cannot guard
//! reads (the import drop zone passes raw drop paths).

use std::path::Path;
use tauri::Window;
use tauri_plugin_fs::FsExt;

/// True when the fs scope allows `path`, i.e. the user picked it in a native
/// dialog this session. False when the fs plugin is not registered.
pub fn scope_allows(window: &Window, path: &Path) -> bool {
    window
        .try_fs_scope()
        .is_some_and(|scope| scope.is_allowed(path))
}

/// Refuses `file_path` unless `is_allowed` accepts it. Kept free of Tauri state
/// so the rule stays unit testable; the message names no path (it can reach the
/// log through the frontend's error reporting).
pub fn ensure_picked(file_path: &str, is_allowed: impl Fn(&Path) -> bool) -> Result<(), String> {
    if is_allowed(Path::new(file_path)) {
        Ok(())
    } else {
        Err("Refused: pick the file in a dialog first".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ensure_picked_allows_a_picked_path() {
        let picked = |path: &Path| path == Path::new("/tmp/config.murmure");
        assert!(ensure_picked("/tmp/config.murmure", picked).is_ok());
    }

    #[test]
    fn test_ensure_picked_refuses_an_unpicked_path() {
        let result = ensure_picked("/tmp/config.murmure", |_| false);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("dialog"));
    }
}
