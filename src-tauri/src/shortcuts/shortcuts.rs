use crate::shortcuts::modifiers::wait_for_modifiers_released;
use crate::shortcuts::registry::ShortcutRegistryState;
use crate::shortcuts::types::{
    recording_state, ActivationMode, KeyEventType, RecordingSource, ShortcutAction,
    ShortcutRegistry, ShortcutState,
};
use log::{debug, info, warn};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const SHORTCUT_COOLDOWN: Duration = Duration::from_millis(250);

/// Covers what the modifier wait cannot: the binding's own letter may still be
/// held, and X11 auto-repeat would then turn the injected paste into several.
/// Also the only margin under Wayland, where the pressed keys are unknown.
const MODIFIER_RELEASE_DELAY: Duration = Duration::from_millis(50);

static PASTE_LAST_ACTIVE: AtomicBool = AtomicBool::new(false);

fn within_cooldown(last: &Mutex<Instant>) -> bool {
    last.lock().elapsed() < SHORTCUT_COOLDOWN
}

/// Records a release now and tells whether the previous one was within the
/// cooldown. Held keys can leak auto-repeat releases (about every 33 ms), so a
/// release this close to the last one is a repeat, not a new keystroke.
/// Example: releases at 0 ms, 33 ms, 66 ms give false, true, true.
fn repeated_release(last: &Mutex<Instant>) -> bool {
    let mut last = last.lock();
    let repeated = last.elapsed() < SHORTCUT_COOLDOWN;
    *last = Instant::now();
    repeated
}

pub(crate) fn is_recording_idle() -> bool {
    *recording_state().source.lock() == RecordingSource::None
}

pub fn handle_shortcut_event(
    app: &AppHandle,
    action: &ShortcutAction,
    mode: &ActivationMode,
    event_type: KeyEventType,
) {
    let shortcut_state = app.state::<ShortcutState>();

    match action {
        ShortcutAction::StartRecording => {
            let app_for_fn = app.clone();
            handle_recording_event(
                app,
                RecordingSource::Standard,
                mode,
                event_type,
                &shortcut_state,
                move || crate::audio::record_audio(&app_for_fn),
            );
        }
        ShortcutAction::PasteLastTranscript => {
            if event_type == KeyEventType::Pressed {
                spawn_paste_last_transcript(app);
            }
        }
        ShortcutAction::CancelRecording => {
            if event_type == KeyEventType::Pressed && !is_recording_idle() {
                force_cancel_recording(app);
            }
        }
    }
}

/// Waits for the physical modifiers: synthetic keys merge with the real
/// keyboard state, so pasting while the binding is still held reaches the
/// target app as the whole combination. Runs off the shortcut thread because
/// on X11 that thread also drains the key events the wait relies on.
pub(crate) fn spawn_paste_last_transcript(app: &AppHandle) {
    let transcript = match crate::history::get_last_transcription(app) {
        Ok(transcript) => transcript,
        Err(e) => {
            warn!("Paste last transcript: no transcript available ({})", e);
            return;
        }
    };

    // Overlapping pastes would fight over the clipboard snapshot.
    if PASTE_LAST_ACTIVE
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        debug!("Paste last transcript: already running, request ignored");
        return;
    }

    let app = app.clone();
    std::thread::spawn(move || {
        wait_for_modifiers_released();
        std::thread::sleep(MODIFIER_RELEASE_DELAY);
        let _ = crate::audio::write_last_transcription(&app, &transcript);
        PASTE_LAST_ACTIVE.store(false, Ordering::SeqCst);
    });
}

fn handle_recording_event<F>(
    app: &AppHandle,
    target: RecordingSource,
    mode: &ActivationMode,
    event_type: KeyEventType,
    shortcut_state: &ShortcutState,
    start_fn: F,
) where
    F: FnOnce() + Send + 'static,
{
    match mode {
        ActivationMode::PushToTalk => {
            pushtotalk_recording_action(app, target, event_type, shortcut_state, start_fn)
        }
        ActivationMode::ToggleToTalk => {
            if event_type == KeyEventType::Released
                && !repeated_release(&recording_state().last_release)
            {
                toggle_recording_action(app, target, shortcut_state, start_fn);
            }
        }
    }
}

fn pushtotalk_recording_action<F>(
    app: &AppHandle,
    target: RecordingSource,
    event_type: KeyEventType,
    _shortcut_state: &ShortcutState,
    start_fn: F,
) where
    F: FnOnce() + Send + 'static,
{
    let mut recording_source = recording_state().source.lock();

    match event_type {
        KeyEventType::Pressed => {
            // a press right after a release is auto-repeat of a held key
            if *recording_source == RecordingSource::None
                && !within_cooldown(&recording_state().last_release)
            {
                start_recording(
                    &mut recording_source,
                    target,
                    || meeting_busy(app),
                    start_fn,
                );
            }
        }
        KeyEventType::Released => {
            *recording_state().last_release.lock() = Instant::now();
            if *recording_source == target {
                pre_stop(app, &mut recording_source);
                drop(recording_source);
                finish_stop(app);
            }
        }
    }
}

pub(crate) fn toggle_recording_action<F>(
    app: &AppHandle,
    target: RecordingSource,
    shortcut_state: &ShortcutState,
    start_fn: F,
) where
    F: FnOnce() + Send + 'static,
{
    let mut recording_source = recording_state().source.lock();

    if *recording_source == target {
        if within_cooldown(&recording_state().last_toggle_start) {
            return;
        }
        shortcut_state.set_toggled(false);
        pre_stop(app, &mut recording_source);
        *recording_state().last_toggle_stop.lock() = Instant::now();
        drop(recording_source);
        finish_stop(app);
    } else if *recording_source == RecordingSource::None {
        if within_cooldown(&recording_state().last_toggle_stop) {
            info!("ToggleToTalk start ignored (cooldown after stop)");
            return;
        }
        if start_recording(
            &mut recording_source,
            target,
            || meeting_busy(app),
            start_fn,
        ) {
            shortcut_state.set_toggled(true);
        }
    }
}

/// Plumed fork (written with Claude Code): while the Réunion page listens, the
/// model and the microphone are taken, so no recording starts and the
/// overlay says why.
fn meeting_busy(app: &AppHandle) -> bool {
    app.state::<crate::meeting::state::MeetingState>()
        .refuses(app, "Recording")
}

/// Starts a recording unless `busy` refuses it; then the source stays idle so
/// the next press starts again instead of stopping nothing.
fn start_recording<B, F>(
    recording_source: &mut RecordingSource,
    target: RecordingSource,
    busy: B,
    start_fn: F,
) -> bool
where
    B: FnOnce() -> bool,
    F: FnOnce() + Send + 'static,
{
    if busy() {
        return false;
    }
    *recording_source = target;
    *recording_state().last_toggle_start.lock() = Instant::now();
    // Run off-thread so shortcut processor stays reactive during
    // ~100ms CPAL init and doesn't queue up auto-repeat events.
    std::thread::spawn(move || {
        start_fn();
        info!("Started {:?} recording", target);
    });
    true
}

fn pre_stop(_app: &AppHandle, recording_source: &mut RecordingSource) {
    *recording_source = RecordingSource::None;
}

fn finish_stop(app: &AppHandle) {
    // Off-thread because stop_recording blocks on transcription and paste
    // (~1s), during which the processor must keep handling keyboard events.
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = crate::audio::stop_recording(&app);
        info!("Stopped recording");
    });
}

pub fn force_cancel_recording(app: &AppHandle) {
    let shortcut_state = app.state::<ShortcutState>();
    shortcut_state.set_toggled(false);
    {
        let mut recording_source = recording_state().source.lock();
        *recording_source = RecordingSource::None;
    }
    crate::audio::cancel_recording(app);
}

#[cfg(target_os = "linux")]
pub fn init_shortcuts(app: AppHandle) {
    let settings = crate::settings::load_settings(&app);
    let registry = ShortcutRegistry::from_settings(&settings);

    app.manage(ShortcutState::new());
    app.manage(ShortcutRegistryState::new(registry));

    crate::shortcuts::platform_linux::init(app);
}

#[cfg(target_os = "windows")]
pub fn init_shortcuts(app: AppHandle) {
    let settings = crate::settings::load_settings(&app);
    let registry = ShortcutRegistry::from_settings(&settings);

    app.manage(ShortcutState::new());
    app.manage(ShortcutRegistryState::new(registry));

    crate::shortcuts::platform_windows::init(app);
}

#[cfg(target_os = "macos")]
pub fn init_shortcuts(app: AppHandle) {
    let settings = crate::settings::load_settings(&app);
    let registry = ShortcutRegistry::from_settings(&settings);

    app.manage(ShortcutState::new());
    app.manage(ShortcutRegistryState::new(registry));

    crate::shortcuts::platform_macos::init(app);
}

#[cfg(test)]
mod tests {
    use super::{repeated_release, start_recording, within_cooldown, SHORTCUT_COOLDOWN};
    use crate::shortcuts::types::RecordingSource;
    use parking_lot::Mutex;
    use std::time::{Duration, Instant};

    #[test]
    fn cooldown_active_for_recent_instant() {
        let recent = Mutex::new(Instant::now());
        assert!(within_cooldown(&recent));
    }

    #[test]
    fn cooldown_inactive_past_threshold() {
        let past = Mutex::new(Instant::now() - SHORTCUT_COOLDOWN - Duration::from_millis(50));
        assert!(!within_cooldown(&past));
    }

    #[test]
    fn cooldown_inactive_at_exact_threshold() {
        let at_boundary = Mutex::new(Instant::now() - SHORTCUT_COOLDOWN);
        assert!(!within_cooldown(&at_boundary));
    }

    #[test]
    fn cooldown_threshold_matches_documented_value() {
        // PTT/Toggle behaviour assumes 250 ms. Larger lets auto-repeat noise
        // through, smaller drops legit very-short taps.
        assert_eq!(SHORTCUT_COOLDOWN, Duration::from_millis(250));
    }

    #[test]
    fn releases_of_a_held_key_count_as_one() {
        // auto-repeat releases leaking every 33 ms must not toggle again
        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
        assert!(!repeated_release(&last));
        assert!(repeated_release(&last));
        assert!(repeated_release(&last));
        *last.lock() = Instant::now() - SHORTCUT_COOLDOWN - Duration::from_millis(50);
        assert!(!repeated_release(&last));
    }

    #[test]
    fn a_refused_start_leaves_the_source_idle() {
        // a meeting is listening: nothing starts and the next press must
        // start again, not stop a dictation that never began
        let mut source = RecordingSource::None;
        let started = start_recording(
            &mut source,
            RecordingSource::Standard,
            || true,
            || panic!("must not start"),
        );
        assert!(!started);
        assert_eq!(source, RecordingSource::None);
    }

    #[test]
    fn an_allowed_start_records() {
        let mut source = RecordingSource::None;
        let (tx, rx) = std::sync::mpsc::channel();
        let started = start_recording(
            &mut source,
            RecordingSource::Standard,
            || false,
            move || tx.send(()).unwrap(),
        );
        assert!(started);
        assert_eq!(source, RecordingSource::Standard);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
