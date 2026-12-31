//! Plumed fork (written with Claude Code): how a transcript goes through the
//! clipboard. It is written with the hints asking clipboard histories and
//! cloud sync to leave it out, and the clipboard is restored after a paste
//! even when the paste failed.

use log::warn;

/// Writes a transcript to the clipboard, marked so that clipboard histories
/// skip it: Windows clipboard history and cloud clipboard
/// (`ExcludeClipboardContentFromMonitorProcessing` is deliberately not set: it
/// would also hide the text from remote desktop clipboard redirection, which
/// pastes into Citrix or RDP sessions rely on), macOS
/// `org.nspasteboard.ConcealedType`, Linux `x-kde-passwordManagerHint`.
/// On Wayland the text goes through wl-copy (see `write_clipboard`), which
/// serves a single MIME type, so no hint goes along. If the marked write fails,
/// the plain one is used, so a hint never costs a paste.
pub(crate) fn write_transcript(text: &str, app_handle: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if crate::utils::platform::is_wayland_session() {
        return super::clipboard::write_clipboard(text, app_handle);
    }
    match write_with_hints(text) {
        Ok(()) => Ok(()),
        Err(e) => {
            warn!("Clipboard write with history hints failed ({e}), writing without them");
            super::clipboard::write_clipboard(text, app_handle)
        }
    }
}

// A fresh arboard handle is fine: on X11 the clipboard plugin keeps one alive
// for the whole run, so dropping this one does not stop serving the text.
fn write_with_hints(text: &str) -> Result<(), arboard::Error> {
    let mut clipboard = arboard::Clipboard::new()?;
    let set = clipboard.set();
    #[cfg(target_os = "windows")]
    let set = {
        use arboard::SetExtWindows;
        set.exclude_from_history().exclude_from_cloud()
    };
    #[cfg(target_os = "macos")]
    let set = {
        use arboard::SetExtApple;
        set.exclude_from_history()
    };
    #[cfg(target_os = "linux")]
    let set = {
        use arboard::SetExtLinux;
        set.exclude_from_history()
    };
    set.text(text)
}

/// Ends a paste: `restore` (putting back what the clipboard held before) runs
/// whatever the paste gave, so a failed Ctrl+V does not leave the transcript in
/// the clipboard against the user's setting. The paste error wins over a
/// restore error, which is then only logged.
pub(crate) fn finish_paste<E: std::fmt::Display>(
    paste_result: Result<(), E>,
    restore: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    let restored = restore();
    match (paste_result, restored) {
        (Err(paste), Err(restore)) => {
            warn!("{restore}");
            Err(paste)
        }
        (Err(paste), Ok(())) => Err(paste),
        (Ok(()), restored) => restored,
    }
}

#[cfg(test)]
mod tests {
    use super::finish_paste;
    use std::cell::Cell;

    #[test]
    fn a_failed_paste_still_restores_the_clipboard() {
        let restored = Cell::new(false);
        let result = finish_paste(Err("no keyboard".into()), || {
            restored.set(true);
            Ok(())
        });
        assert!(restored.get());
        assert_eq!(result, Err("no keyboard".to_string()));
    }

    #[test]
    fn the_paste_error_wins_over_the_restore_error() {
        let result = finish_paste(Err("no keyboard".into()), || Err("busy".into()));
        assert_eq!(result, Err("no keyboard".to_string()));
    }

    #[test]
    fn a_restore_error_after_a_good_paste_is_reported() {
        assert_eq!(
            finish_paste(Ok(()), || Err("busy".into())),
            Err("busy".to_string())
        );
        assert_eq!(finish_paste(Ok(()), || Ok::<(), String>(())), Ok(()));
    }
}
