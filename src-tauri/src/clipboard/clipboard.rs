use super::snapshot::ClipboardSnapshot;
use super::transcript::{finish_paste, write_transcript};
use super::types::PasteOutcome;
use crate::settings;
use crate::settings::PasteMethod;
use enigo::{Key, Keyboard};
use log::{debug, warn};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::sync::Mutex;
#[cfg(target_os = "linux")]
use std::sync::OnceLock;
use tauri::{Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// Held by every clipboard write and paste. Two pastes at once (a phone
/// recording finishing during a local dictation, "paste last" during a
/// paste) would each write and later restore the clipboard around the
/// other's Ctrl+V: one text pasted twice and the other never, or the
/// clipboard's previous content (an earlier dictation) pasted instead.
static PASTE_LOCK: Mutex<()> = Mutex::new(());

fn one_at_a_time<T>(clipboard_use: impl FnOnce() -> T) -> T {
    let _guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clipboard_use()
}

pub fn paste(text: &str, app_handle: &tauri::AppHandle) -> Result<PasteOutcome, String> {
    let app_settings = settings::load_settings(app_handle);
    one_at_a_time(|| {
        if !app_settings.auto_insert {
            if app_settings.copy_to_clipboard {
                write_transcript(text, app_handle)?;
            }
            return Ok(PasteOutcome::Pasted);
        }
        paste_with_delay(text, app_handle, &app_settings, 100).map_err(|failure| failure.message)
    })
}

pub fn paste_last_transcript(
    text: &str,
    app_handle: &tauri::AppHandle,
) -> Result<PasteOutcome, String> {
    let app_settings = settings::load_settings(app_handle);
    one_at_a_time(|| {
        paste_with_delay(text, app_handle, &app_settings, 400).map_err(|failure| failure.message)
    })
}

pub fn copy_to_clipboard(text: &str, app_handle: &tauri::AppHandle) -> Result<(), String> {
    one_at_a_time(|| write_transcript(text, app_handle))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteErrorOrigin {
    WaylandInject,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteFailureStage {
    Paste,
    ClipboardRestore,
}

#[derive(Debug, PartialEq, Eq)]
struct PasteFailure {
    message: String,
    origin: PasteErrorOrigin,
    stage: PasteFailureStage,
}

impl PasteFailure {
    fn wayland_inject(message: String) -> Self {
        Self {
            message,
            origin: PasteErrorOrigin::WaylandInject,
            stage: PasteFailureStage::Paste,
        }
    }

    fn other(message: String) -> Self {
        Self {
            message,
            origin: PasteErrorOrigin::Other,
            stage: PasteFailureStage::Paste,
        }
    }

    fn clipboard_restore(message: String) -> Self {
        Self {
            message,
            origin: PasteErrorOrigin::Other,
            stage: PasteFailureStage::ClipboardRestore,
        }
    }
}

impl From<String> for PasteFailure {
    fn from(message: String) -> Self {
        Self::other(message)
    }
}

impl std::fmt::Display for PasteFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PasteNotification {
    InjectAvailable,
    InjectUnavailable,
    PasteFailed,
    ClipboardRestoreFailed,
    None,
}

fn paste_notification(
    result: &Result<PasteOutcome, PasteFailure>,
    wayland_session: bool,
) -> PasteNotification {
    match result {
        Ok(PasteOutcome::Pasted) if wayland_session => PasteNotification::InjectAvailable,
        Ok(_) => PasteNotification::None,
        Err(failure) if failure.stage == PasteFailureStage::ClipboardRestore => {
            PasteNotification::ClipboardRestoreFailed
        }
        Err(failure) => match failure.origin {
            PasteErrorOrigin::WaylandInject => PasteNotification::InjectUnavailable,
            PasteErrorOrigin::Other => PasteNotification::PasteFailed,
        },
    }
}

fn paste_with_delay(
    text: &str,
    app_handle: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    macos_delay_ms: u64,
) -> Result<PasteOutcome, PasteFailure> {
    let result = paste_with_delay_inner(text, app_handle, app_settings, macos_delay_ms);
    emit_paste_result(app_handle, &result);
    result
}

// Local dictation, paste-last and PhoneMic all come through this wrapper, so
// none of their callers can silently swallow an automatic paste failure.
fn emit_paste_result(app_handle: &tauri::AppHandle, result: &Result<PasteOutcome, PasteFailure>) {
    #[cfg(target_os = "linux")]
    let wayland_session = crate::utils::platform::is_wayland_session();
    #[cfg(not(target_os = "linux"))]
    let wayland_session = false;

    match (paste_notification(result, wayland_session), result) {
        (PasteNotification::InjectAvailable, _) => {
            // Idempotent recovery notice: a successful retry dismisses the
            // persistent udev warning, and no prior warning makes this a no-op.
            let _ = app_handle.emit("wayland-inject-available", ());
        }
        (PasteNotification::InjectUnavailable, Err(failure)) => {
            // Only an actual injection error invalidates the handle. Stored
            // state must never decide the origin of a newer clipboard error.
            #[cfg(target_os = "linux")]
            let payload = crate::utils::wayland_inject::mark_unavailable(failure.message.clone());
            #[cfg(not(target_os = "linux"))]
            let payload = failure.message.clone();
            // The toast also says that the dictation is in history.
            // Do not stack a second generic error on the same failure.
            let _ = app_handle.emit("wayland-inject-unavailable", payload);
        }
        (PasteNotification::ClipboardRestoreFailed, Err(failure)) => {
            // Reaching the restore stage means the Wayland paste itself
            // succeeded, so an older injection warning is stale too.
            if wayland_session {
                let _ = app_handle.emit("wayland-inject-available", ());
            }
            let _ = app_handle.emit("clipboard-restore-failed", failure.message.clone());
        }
        (PasteNotification::PasteFailed, Err(failure)) => {
            let _ = app_handle.emit("paste-failed", failure.message.clone());
        }
        _ => {}
    }
}

#[allow(unused_variables)]
fn paste_with_delay_inner(
    text: &str,
    app_handle: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    macos_delay_ms: u64,
) -> Result<PasteOutcome, PasteFailure> {
    if crate::utils::platform::foreground_window_is_elevated() {
        write_transcript(text, app_handle)?;
        warn!("Foreground window runs as administrator, the text was left in the clipboard");
        return Ok(PasteOutcome::Blocked);
    }

    if app_settings.paste_method == PasteMethod::Direct {
        return paste_direct(text, app_handle).map(|()| PasteOutcome::Pasted);
    }

    let snapshot = ClipboardSnapshot::capture(app_handle);

    write_transcript(text, app_handle)?;

    #[cfg(target_os = "linux")]
    {
        let sleep_ms = if crate::utils::platform::is_wayland_session() {
            wayland_post_clipboard_delay_ms()
        } else {
            150
        };
        std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
    }
    #[cfg(target_os = "macos")]
    std::thread::sleep(std::time::Duration::from_millis(macos_delay_ms));
    #[cfg(target_os = "windows")]
    std::thread::sleep(std::time::Duration::from_millis(50));

    log::debug!(
        "paste_with_delay calling send_paste, method={:?}, text_len={}",
        app_settings.paste_method,
        text.len()
    );
    let shortcut_state = app_handle.state::<crate::shortcuts::types::ShortcutState>();
    shortcut_state.set_suspended(true);
    let paste_result = send_paste(&app_settings.paste_method, app_handle);
    log::debug!("paste_with_delay send_paste returned Ok");

    #[cfg(target_os = "linux")]
    std::thread::sleep(std::time::Duration::from_millis(200));
    #[cfg(target_os = "macos")]
    std::thread::sleep(std::time::Duration::from_millis(200));
    #[cfg(target_os = "windows")]
    std::thread::sleep(std::time::Duration::from_millis(100));

    shortcut_state.set_suspended(false);
    finish_paste(paste_result, || {
        if app_settings.copy_to_clipboard {
            return Ok(());
        }
        snapshot.restore(app_handle).map_err(|e| {
            PasteFailure::clipboard_restore(format!("Failed to restore clipboard: {}", e))
        })
    })
    .map(|()| PasteOutcome::Pasted)
}

pub(crate) fn write_clipboard(text: &str, app_handle: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        if crate::utils::platform::is_wayland_session() {
            if is_wl_copy_available() {
                match wl_copy_bytes(text.as_bytes(), None) {
                    Ok(()) => {
                        debug!("Clipboard written via wl-copy ({} bytes)", text.len());
                        return Ok(());
                    }
                    Err(e) => {
                        warn!("wl-copy failed: {}, falling back to Tauri clipboard", e);
                    }
                }
            } else {
                warn_wl_copy_missing_once();
            }
        }
    }

    app_handle
        .clipboard()
        .write_text(text)
        .map_err(|e| format!("Failed to write to clipboard: {}", e))
}

#[cfg(target_os = "linux")]
fn is_wl_copy_available() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| {
        Command::new("which")
            .arg("wl-copy")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn is_wl_paste_available() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| {
        Command::new("which")
            .arg("wl-paste")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    })
}

#[cfg(target_os = "linux")]
fn warn_wl_copy_missing_once() {
    static LOGGED: OnceLock<()> = OnceLock::new();
    LOGGED.get_or_init(|| {
        warn!(
            "wl-copy not found, falling back to Tauri clipboard (paste may fail under Wayland; \
             install the `wl-clipboard` package to fix it)"
        );
    });
}

// stdin (not argv) keeps the payload off ARG_MAX limits and out of `ps`.
// Stdio::null on stdout/stderr is required: wl-copy forks a persistent
// daemon that inherits the parent fds; piping them blocks wait() forever.
#[cfg(target_os = "linux")]
pub(crate) fn wl_copy_bytes(payload: &[u8], mime: Option<&str>) -> Result<(), String> {
    use std::io::Write;

    let mut command = Command::new("wl-copy");
    if let Some(mime) = mime {
        command.arg("-t").arg(mime);
    }

    let mut child = command
        .arg("--")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn wl-copy: {}", e))?;

    {
        let stdin = child
            .stdin
            .as_mut()
            .ok_or_else(|| "wl-copy stdin unavailable".to_string())?;
        stdin
            .write_all(payload)
            .map_err(|e| format!("Failed to write to wl-copy stdin: {}", e))?;
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed to wait for wl-copy: {}", e))?;

    if !status.success() {
        return Err(format!("wl-copy exited with status {:?}", status.code()));
    }

    Ok(())
}

#[cfg(target_os = "linux")]
pub(crate) fn wl_paste_types() -> Result<Vec<String>, String> {
    let output = Command::new("wl-paste")
        .arg("--list-types")
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to spawn wl-paste: {}", e))?;

    if !output.status.success() {
        debug!("wl-paste --list-types returned no selection");
        return Ok(Vec::new());
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(target_os = "linux")]
pub(crate) fn wl_paste_bytes(mime: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("wl-paste")
        .arg("--no-newline")
        .arg("-t")
        .arg(mime)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to spawn wl-paste: {}", e))?;

    match output.status.success() {
        true => Ok(output.stdout),
        false => Err(format!("exited with status {:?}", output.status.code())),
    }
}

// Typing a control character presses a key: enigo sends U+0008 as a
// Backspace, U+001B as Escape, U+0016 as the Ctrl+V a Windows edit control
// pastes on, U+000D as Enter. A text rule or a list saved before its checks
// could carry one, or an invisible character, so only newlines and tabs,
// typed as line breaks and indents, remain of them.
fn typable_text(text: &str) -> String {
    text.chars()
        .filter(|&c| !crate::utils::user_text::is_unsafe_char_besides_lines(c))
        .collect()
}

#[cfg(target_os = "macos")]
const MACOS_TEXT_CHUNK_CHARS: usize = 20;
#[cfg(target_os = "macos")]
const MACOS_TEXT_CHUNK_PAUSE: std::time::Duration = std::time::Duration::from_millis(20);

#[allow(unused_variables)]
fn paste_direct(text: &str, app_handle: &tauri::AppHandle) -> Result<(), PasteFailure> {
    let text = &typable_text(text);
    #[cfg(target_os = "linux")]
    {
        if crate::utils::platform::is_wayland_session() {
            return paste_direct_wayland(text).map_err(PasteFailure::wayland_inject);
        }
    }

    log::debug!("paste_direct: enigo path (len={})", text.len());
    crate::utils::enigo_session::with_enigo(app_handle, |enigo| type_text(enigo, text))
        .map_err(PasteFailure::other)
}

#[cfg(not(target_os = "macos"))]
fn type_text(enigo: &mut enigo::Enigo, text: &str) -> Result<(), String> {
    enigo
        .text(text)
        .map_err(|e| format!("Failed to type text: {}", e))
}

#[cfg(target_os = "macos")]
fn type_text(enigo: &mut enigo::Enigo, text: &str) -> Result<(), String> {
    for (index, chunk) in split_into_chunks(text, MACOS_TEXT_CHUNK_CHARS)
        .into_iter()
        .enumerate()
    {
        if index > 0 {
            std::thread::sleep(MACOS_TEXT_CHUNK_PAUSE);
        }
        enigo
            .text(chunk)
            .map_err(|e| format!("Failed to type text: {}", e))?;
    }
    Ok(())
}

#[cfg(any(target_os = "macos", test))]
fn split_into_chunks(text: &str, max_chars: usize) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    for (count, (index, _)) in text.char_indices().enumerate() {
        if count > 0 && count % max_chars == 0 {
            chunks.push(&text[start..index]);
            start = index;
        }
    }
    if start < text.len() {
        chunks.push(&text[start..]);
    }
    chunks
}

// Resolve against the active layout first, so accented text is typed
// natively and only truly unreachable chars are folded or dropped.
// Direct mode never touches the clipboard: a device or keycode failure
// is propagated, never compensated by a paste.
#[cfg(target_os = "linux")]
fn paste_direct_wayland(text: &str) -> Result<(), String> {
    let resolved = crate::utils::wayland_xkb::resolve_for_typing(text);
    log::debug!(
        "paste_direct: wayland type_text path (len={})",
        resolved.len()
    );

    crate::utils::wayland_inject::type_text(&resolved).map_err(|e| e.to_string())
}

// 150 ms lets the Wayland clipboard write propagate. Add 400 ms after a
// recent overlay destroy so KWin restores keyboard focus before Ctrl+V
// fires; otherwise synthetic keys land in the void.
#[cfg(target_os = "linux")]
fn wayland_post_clipboard_delay_ms() -> u64 {
    let mut sleep_ms: u64 = 150;
    if crate::overlay::overlay::millis_since_last_overlay_hide() < 2000 {
        sleep_ms += 400;
    }
    sleep_ms
}

#[allow(unused_variables)]
fn send_paste(
    paste_method: &PasteMethod,
    app_handle: &tauri::AppHandle,
) -> Result<(), PasteFailure> {
    #[cfg(target_os = "linux")]
    {
        if crate::utils::platform::is_wayland_session() {
            let shift = *paste_method == PasteMethod::CtrlShiftV;
            log::debug!(
                "send_paste: Wayland path (uinput Ctrl+{}V)",
                if shift { "Shift+" } else { "" }
            );
            return crate::utils::wayland_inject::paste(shift)
                .map_err(PasteFailure::wayland_inject);
        }
    }

    log::debug!("send_paste: enigo path ({:?})", paste_method);

    #[cfg(target_os = "macos")]
    let (modifier_key, key_code) = (Key::Meta, command_key(app_handle, 'v', ANSI_V_KEYCODE));
    #[cfg(target_os = "windows")]
    let (modifier_key, key_code) = (Key::Control, Key::Other(0x56));
    #[cfg(target_os = "linux")]
    let (modifier_key, key_code) = (Key::Control, Key::Unicode('v'));

    crate::utils::enigo_session::with_enigo(app_handle, |enigo| {
        enigo
            .key(modifier_key, enigo::Direction::Press)
            .map_err(|e| format!("Failed to press modifier key: {}", e))?;

        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if *paste_method == PasteMethod::CtrlShiftV {
            enigo
                .key(Key::Shift, enigo::Direction::Press)
                .map_err(|e| format!("Failed to press Shift key: {}", e))?;
        }

        enigo
            .key(key_code, enigo::Direction::Press)
            .map_err(|e| format!("Failed to press V key: {}", e))?;

        std::thread::sleep(std::time::Duration::from_millis(50));

        enigo
            .key(key_code, enigo::Direction::Release)
            .map_err(|e| format!("Failed to release V key: {}", e))?;

        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if *paste_method == PasteMethod::CtrlShiftV {
            enigo
                .key(Key::Shift, enigo::Direction::Release)
                .map_err(|e| format!("Failed to release Shift key: {}", e))?;
        }

        enigo
            .key(modifier_key, enigo::Direction::Release)
            .map_err(|e| format!("Failed to release modifier key: {}", e))?;

        Ok(())
    })
    .map_err(PasteFailure::other)
}

#[cfg(target_os = "macos")]
const ANSI_V_KEYCODE: u16 = 9;
#[cfg(target_os = "macos")]
const KEYCODE_RESOLVE_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(200);

#[cfg(target_os = "macos")]
fn command_key(app_handle: &tauri::AppHandle, target: char, ansi_keycode: u16) -> Key {
    match resolve_command_keycode(app_handle, target) {
        Ok(keycode) => {
            debug!("Cmd+{} resolved to keycode {}", target, keycode);
            Key::Other(u32::from(keycode))
        }
        Err(e) => {
            warn!(
                "Could not resolve Cmd+{} for the active keyboard layout ({}), using ANSI keycode {}",
                target, e, ansi_keycode
            );
            Key::Other(u32::from(ansi_keycode))
        }
    }
}

#[cfg(target_os = "macos")]
fn resolve_command_keycode(app_handle: &tauri::AppHandle, target: char) -> Result<u16, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app_handle
        .run_on_main_thread(move || {
            let _ = tx.send(crate::shortcuts::command_keycode_for_char(target));
        })
        .map_err(|e| format!("main thread unavailable: {}", e))?;
    rx.recv_timeout(KEYCODE_RESOLVE_TIMEOUT)
        .map_err(|e| format!("no answer from the main thread: {}", e))?
        .ok_or_else(|| "no key produces it".to_string())
}

#[cfg(test)]
mod tests {
    use super::super::transcript::finish_paste;
    use super::{
        one_at_a_time, paste_notification, split_into_chunks, typable_text, PasteErrorOrigin,
        PasteFailure, PasteFailureStage, PasteNotification, PasteOutcome,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn clipboard_uses_never_overlap() {
        static ACTIVE: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        let threads: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    one_at_a_time(|| {
                        let now = ACTIVE.fetch_add(1, Ordering::SeqCst) + 1;
                        MOST.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        ACTIVE.fetch_sub(1, Ordering::SeqCst);
                    })
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(MOST.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn typed_text_keeps_no_control_key_but_newlines_and_tabs() {
        assert_eq!(
            typable_text("a\u{8}\u{8}b\u{1b}\u{16}\r\nc\td\u{7f}\u{85}é\u{200b}\u{202e}\u{202f}:"),
            "ab\nc\tdé\u{202f}:"
        );
    }

    #[test]
    fn should_keep_order_and_accents_when_text_spans_several_chunks() {
        let text = "C'est peut-être même en tant qu'adhérent que j'utilise le plus Apiglio. ";

        let chunks = split_into_chunks(text, 20);

        assert_eq!(
            chunks,
            vec![
                "C'est peut-être même",
                " en tant qu'adhérent",
                " que j'utilise le pl",
                "us Apiglio. ",
            ]
        );
    }

    #[test]
    fn should_return_a_single_chunk_when_text_fits_in_one_chunk() {
        let text = "Bonjour";

        let chunks = split_into_chunks(text, 20);

        assert_eq!(chunks, vec!["Bonjour"]);
    }

    #[test]
    fn should_not_add_an_empty_chunk_when_length_is_a_multiple_of_chunk_size() {
        let chunk = "a".repeat(20);
        let text = chunk.repeat(2);

        let chunks = split_into_chunks(&text, 20);

        assert_eq!(chunks, vec![chunk.as_str(), chunk.as_str()]);
    }

    #[test]
    fn paste_notifications_cover_success_blocked_and_actual_inject_failure() {
        let pasted = Ok(PasteOutcome::Pasted);
        assert_eq!(
            paste_notification(&pasted, true),
            PasteNotification::InjectAvailable
        );
        assert_eq!(paste_notification(&pasted, false), PasteNotification::None);

        let blocked = Ok(PasteOutcome::Blocked);
        assert_eq!(paste_notification(&blocked, true), PasteNotification::None);

        let inject_failed = Err(PasteFailure::wayland_inject(
            "device disconnected".to_string(),
        ));
        assert_eq!(
            paste_notification(&inject_failed, true),
            PasteNotification::InjectUnavailable
        );
        assert_eq!(
            paste_notification(&inject_failed, false),
            PasteNotification::InjectUnavailable,
            "the actual error origin, not session detection, selects the event"
        );
    }

    #[test]
    fn clipboard_failure_stays_generic_with_an_old_inject_error() {
        // An earlier inject error may still be stored elsewhere. This selector
        // receives only the new result, so that old error cannot relabel it.
        let _old_inject_error = PasteFailure::wayland_inject("old denial".to_string());
        let clipboard_failed = Err(PasteFailure::other("clipboard busy".to_string()));

        assert_eq!(
            paste_notification(&clipboard_failed, true),
            PasteNotification::PasteFailed
        );
        assert_eq!(
            paste_notification(&clipboard_failed, false),
            PasteNotification::PasteFailed
        );
    }

    #[test]
    fn finish_paste_preserves_the_actual_error_origin_and_stage() {
        let inject_then_restore_failed = finish_paste(
            Err(PasteFailure::wayland_inject(
                "device disconnected".to_string(),
            )),
            || {
                Err(PasteFailure::clipboard_restore(
                    "clipboard busy".to_string(),
                ))
            },
        );
        let inject_failure = inject_then_restore_failed.unwrap_err();
        assert_eq!(inject_failure.origin, PasteErrorOrigin::WaylandInject);
        assert_eq!(inject_failure.stage, PasteFailureStage::Paste);

        let restore_failed_after_success = finish_paste(Ok(()), || {
            Err(PasteFailure::clipboard_restore(
                "clipboard busy".to_string(),
            ))
        });
        let restore_failure = restore_failed_after_success.unwrap_err();
        assert_eq!(restore_failure.origin, PasteErrorOrigin::Other);
        assert_eq!(restore_failure.stage, PasteFailureStage::ClipboardRestore);
        assert_eq!(
            paste_notification(&Err(restore_failure), true),
            PasteNotification::ClipboardRestoreFailed
        );
    }
}
