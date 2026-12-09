// Plumed fork (written with Claude Code): spare recording overlay for X11.
//
// Without gtk-layer-shell, the overlay window is destroyed when hidden (a
// reused window shows stale transparent frames) and created again by the
// next dictation, so its webview loaded from scratch after the shortcut and
// the overlay appeared a few hundred ms late. A window that was never shown
// carries no stale frame, so once the old one is gone a fresh hidden window
// is created in the background, and `show_recording_overlay` presents it
// as is instead of destroying it.

use log::debug;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const LABEL: &str = "recording_overlay";

// Long enough for the asynchronous destroy of the old window to finish and
// for the focus to go back to the app receiving the paste.
const SPARE_DELAY: Duration = Duration::from_millis(800);

// True while the existing hidden overlay window has never been shown.
static FRESH: AtomicBool = AtomicBool::new(false);

/// Only the "recording" mode hides the overlay between dictations: "always"
/// keeps it on screen and "hidden" never shows it. Layer-shell windows are
/// hidden, not destroyed, so they need no spare either.
pub(crate) fn wants_spare(overlay_mode: &str, layer_shell: bool) -> bool {
    overlay_mode == "recording" && !layer_shell
}

pub(crate) fn mark_fresh() {
    FRESH.store(true, Ordering::SeqCst);
}

pub(crate) fn clear() {
    FRESH.store(false, Ordering::SeqCst);
}

/// Whether the hidden window may be shown without being recreated. Consumes
/// the flag: once shown, the window is no longer fresh.
pub(crate) fn take_fresh() -> bool {
    FRESH.swap(false, Ordering::SeqCst)
}

/// Creates the spare window after `SPARE_DELAY`, on the main thread (GTK),
/// unless a window already exists by then (a dictation started meanwhile, or
/// the old window is still being destroyed: the next hide tries again).
pub(crate) fn schedule(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SPARE_DELAY);
        let app_for_main = app.clone();
        let _ = app.run_on_main_thread(move || {
            let mode = crate::settings::load_settings(&app_for_main).overlay_mode;
            if !wants_spare(&mode, false) || app_for_main.get_webview_window(LABEL).is_some() {
                return;
            }
            super::overlay::create_recording_overlay(&app_for_main);
            if app_for_main.get_webview_window(LABEL).is_some()
                && wants_spare(&mode, super::overlay::is_layer_shell_active())
            {
                mark_fresh();
                debug!("Spare recording overlay ready");
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_recording_mode_without_layer_shell_wants_a_spare() {
        assert!(wants_spare("recording", false));
        assert!(!wants_spare("recording", true));
        assert!(!wants_spare("always", false));
        assert!(!wants_spare("hidden", false));
    }

    // One test: FRESH is process-wide, so separate cases would race.
    #[test]
    fn showing_consumes_the_fresh_flag() {
        mark_fresh();
        assert!(take_fresh());
        assert!(!take_fresh());
        mark_fresh();
        clear();
        assert!(!take_fresh());
    }
}
