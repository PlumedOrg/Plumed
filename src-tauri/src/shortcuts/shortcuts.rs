use crate::audio::types::AudioState;
use crate::shortcuts::modifiers::wait_for_modifiers_released;
use crate::shortcuts::registry::ShortcutRegistryState;
use crate::shortcuts::types::{
    recording_state, ActivationMode, HoldOrToggleStep, KeyEventType, RecordingSource,
    ShortcutAction, ShortcutRegistry, ShortcutState,
};
use log::debug;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const SHORTCUT_COOLDOWN: Duration = Duration::from_millis(250);
const HOLD_THRESHOLD: Duration = Duration::from_millis(300);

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

pub(crate) fn has_cancellable_work(app: &AppHandle) -> bool {
    !is_recording_idle() || app.state::<AudioState>().is_session_active()
}

pub fn handle_shortcut_event(
    app: &AppHandle,
    action: &ShortcutAction,
    mode: &ActivationMode,
    event_type: KeyEventType,
) {
    let event_at = Instant::now();
    let shortcut_state = app.state::<ShortcutState>();

    match action {
        ShortcutAction::StartRecording => {
            let app_for_fn = app.clone();
            handle_recording_event(
                app,
                RecordingSource::Standard,
                mode,
                event_type,
                event_at,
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
            if event_type == KeyEventType::Pressed && has_cancellable_work(app) {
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
            debug!("Paste last transcript: no transcript available ({})", e);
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
    event_at: Instant,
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
        ActivationMode::HoldOrToggle => hold_or_toggle_recording_action(
            app,
            target,
            event_type,
            event_at,
            shortcut_state,
            start_fn,
        ),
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

fn hold_or_toggle_recording_action<F>(
    app: &AppHandle,
    target: RecordingSource,
    event_type: KeyEventType,
    event_at: Instant,
    shortcut_state: &ShortcutState,
    start_fn: F,
) where
    F: FnOnce() + Send + 'static,
{
    let mut recording_source = recording_state().source.lock();
    let held_for = event_at.saturating_duration_since(*recording_state().last_press.lock());

    match hold_or_toggle_step(
        event_type,
        *recording_source,
        target,
        shortcut_state.is_toggled(),
        held_for,
    ) {
        HoldOrToggleStep::Start => {
            if within_cooldown(&recording_state().last_toggle_stop) {
                debug!("HoldOrToggle start ignored (cooldown after stop)");
                return;
            }
            shortcut_state.set_toggled(false);
            *recording_state().last_press.lock() = event_at;
            start_recording(
                &mut recording_source,
                target,
                || meeting_busy(app),
                start_fn,
            );
        }
        HoldOrToggleStep::StopToggled => {
            if within_cooldown(&recording_state().last_toggle_start) {
                return;
            }
            shortcut_state.set_toggled(false);
            pre_stop(app, &mut recording_source);
            *recording_state().last_toggle_stop.lock() = Instant::now();
            drop(recording_source);
            finish_stop(app);
        }
        HoldOrToggleStep::StopHeld => {
            pre_stop(app, &mut recording_source);
            drop(recording_source);
            finish_stop(app);
        }
        HoldOrToggleStep::Latch => shortcut_state.set_toggled(true),
        HoldOrToggleStep::Ignore => {}
    }
}

fn hold_or_toggle_step(
    event_type: KeyEventType,
    source: RecordingSource,
    target: RecordingSource,
    toggled: bool,
    held_for: Duration,
) -> HoldOrToggleStep {
    match event_type {
        KeyEventType::Pressed if source == RecordingSource::None => HoldOrToggleStep::Start,
        KeyEventType::Pressed if source == target && toggled => HoldOrToggleStep::StopToggled,
        KeyEventType::Pressed => HoldOrToggleStep::Ignore,
        KeyEventType::Released if source != target || toggled => HoldOrToggleStep::Ignore,
        KeyEventType::Released if held_for >= HOLD_THRESHOLD => HoldOrToggleStep::StopHeld,
        KeyEventType::Released => HoldOrToggleStep::Latch,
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
            debug!("ToggleToTalk start ignored (cooldown after stop)");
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
        debug!("Started {:?} recording", target);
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
        debug!("Stopped recording");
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
    use super::{
        hold_or_toggle_step, repeated_release, start_recording, within_cooldown, HoldOrToggleStep,
        HOLD_THRESHOLD, SHORTCUT_COOLDOWN,
    };
    use crate::shortcuts::types::{KeyEventType, RecordingSource};
    use parking_lot::Mutex;
    use std::time::{Duration, Instant};

    const SHORT: Duration = Duration::from_millis(120);

    #[test]
    fn hold_or_toggle_press_starts_when_idle() {
        let step = hold_or_toggle_step(
            KeyEventType::Pressed,
            RecordingSource::None,
            RecordingSource::Standard,
            false,
            Duration::ZERO,
        );
        assert_eq!(step, HoldOrToggleStep::Start);
    }

    #[test]
    fn hold_or_toggle_short_release_keeps_recording_until_next_press() {
        let release = hold_or_toggle_step(
            KeyEventType::Released,
            RecordingSource::Standard,
            RecordingSource::Standard,
            false,
            SHORT,
        );
        assert_eq!(release, HoldOrToggleStep::Latch);

        let next_press = hold_or_toggle_step(
            KeyEventType::Pressed,
            RecordingSource::Standard,
            RecordingSource::Standard,
            true,
            Duration::from_secs(5),
        );
        assert_eq!(next_press, HoldOrToggleStep::StopToggled);
    }

    #[test]
    fn hold_or_toggle_release_after_threshold_stops() {
        for held_for in [HOLD_THRESHOLD, Duration::from_secs(4)] {
            let step = hold_or_toggle_step(
                KeyEventType::Released,
                RecordingSource::Standard,
                RecordingSource::Standard,
                false,
                held_for,
            );
            assert_eq!(step, HoldOrToggleStep::StopHeld);
        }
    }

    #[test]
    fn hold_or_toggle_release_is_ignored_once_toggled() {
        let step = hold_or_toggle_step(
            KeyEventType::Released,
            RecordingSource::Standard,
            RecordingSource::Standard,
            true,
            Duration::from_secs(4),
        );
        assert_eq!(step, HoldOrToggleStep::Ignore);
    }

    #[test]
    fn hold_or_toggle_press_on_untoggled_recording_is_ignored() {
        let step = hold_or_toggle_step(
            KeyEventType::Pressed,
            RecordingSource::Standard,
            RecordingSource::Standard,
            false,
            Duration::ZERO,
        );
        assert_eq!(step, HoldOrToggleStep::Ignore);
    }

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
