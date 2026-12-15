// Philips SpeechMike Premium Air buttons as Plumed shortcuts (Windows only).
// Ported from the Centre Hospitalier de Vauclaire fork of Murmure
// (https://github.com/dev-vauclaire/murmure-hospital, AGPL-3.0): REC records
// with the activation mode of the dictation shortcut, the cancel buttons cancel,
// and the paste button pastes the last transcript, all through the same
// handler as the keyboard shortcuts.
// TODO: never tried with a real SpeechMike, only unit tested and compiled for Windows.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::AppHandle;

/// Set while the user (setting `speechmike_enabled`) or the administrator policy
/// turned the SpeechMike off. It is also the stop flag of the device service, so
/// turning it off releases the device within a second.
static OFF: AtomicBool = AtomicBool::new(false);

/// Turns the SpeechMike on or off, live.
pub fn set_enabled(enabled: bool) {
    OFF.store(!enabled, Ordering::SeqCst);
}

/// Starts watching for a SpeechMike on a background thread. No-op outside Windows.
/// The thread runs even while the setting is off, so it can be turned on live.
pub fn init(app: &AppHandle) {
    // Already off when the administrator policy forbids it (`Policy::enforce`).
    set_enabled(crate::settings::load_settings(app).speechmike_enabled);
    #[cfg(target_os = "windows")]
    {
        let app = app.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("speechmike".into())
            .spawn(move || runtime::run(&app))
        {
            log::warn!("SpeechMike: could not start its thread: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = app;
}

#[cfg(target_os = "windows")]
mod runtime {
    use std::sync::atomic::Ordering;
    use std::thread;
    use std::time::Duration;

    use tauri::{AppHandle, Manager};

    use super::super::types::{ControlAction, Controls};
    use super::super::windows::{self, Event, Status};
    use crate::shortcuts::shortcuts::{force_cancel_recording, is_recording_idle};
    use crate::shortcuts::types::KeyEventType;
    use crate::shortcuts::{
        handle_shortcut_event, ActivationMode, ShortcutAction, ShortcutRegistryState, ShortcutState,
    };

    const RESTART_DELAY: Duration = Duration::from_secs(5);
    /// How often a turned off SpeechMike checks whether it was turned back on.
    const OFF_POLL: Duration = Duration::from_secs(1);

    struct Runtime<'a> {
        app: &'a AppHandle,
        controls: Controls,
        ready: bool,
        /// A recording started by the SpeechMike, so only that one is cancelled
        /// when the buttons get disarmed.
        owns_recording: bool,
    }

    pub(super) fn run(app: &AppHandle) {
        let mut runtime = Runtime {
            app,
            controls: Controls::default(),
            ready: false,
            owns_recording: false,
        };
        loop {
            if super::OFF.load(Ordering::SeqCst) {
                thread::sleep(OFF_POLL);
                continue;
            }
            let result = windows::run_service(&super::OFF, |event| runtime.on_event(event));
            runtime.disarm();
            if super::OFF.load(Ordering::SeqCst) {
                log::info!("SpeechMike: turned off");
                continue;
            }
            if let Err(error) = result {
                log::warn!("SpeechMike: {error}, retrying in 5 s");
            }
            thread::sleep(RESTART_DELAY);
        }
    }

    impl Runtime<'_> {
        fn on_event(&mut self, event: Event) {
            match event {
                Event::Status(status) => {
                    log_status(status);
                    self.ready = status == Status::Connected;
                    self.controls.reset_baseline();
                }
                Event::Buttons(update) => {
                    if !self.ready {
                        return;
                    }
                    self.controls.observe_baseline(&update);
                    let mode = self
                        .app
                        .state::<ShortcutRegistryState>()
                        .0
                        .read()
                        .global_activation_mode();
                    for action in self.controls.buttons(update, mode) {
                        self.dispatch(action);
                    }
                }
                Event::Tick => {
                    if is_recording_idle() {
                        self.owns_recording = false;
                    }
                    let shortcuts = self.app.state::<ShortcutState>();
                    let enabled = self.ready
                        && self.controls.baseline_ready
                        && !shortcuts.is_suspended()
                        && !shortcuts.is_capturing();
                    self.set_enabled(enabled);
                }
            }
        }

        fn set_enabled(&mut self, enabled: bool) {
            if let Some(action) = self.controls.set_enabled(enabled) {
                self.dispatch(action);
            }
            self.controls.set_record_available(enabled);
        }

        fn disarm(&mut self) {
            self.ready = false;
            self.controls.reset_baseline();
            self.set_enabled(false);
        }

        fn dispatch(&mut self, action: ControlAction) {
            match action {
                ControlAction::Record(mode, event) => {
                    if matches!(event, KeyEventType::Pressed) && is_recording_idle() {
                        self.owns_recording = true;
                    }
                    self.shortcut(ShortcutAction::StartRecording, mode, event);
                }
                ControlAction::Cancel => self.shortcut(
                    ShortcutAction::CancelRecording,
                    ActivationMode::PushToTalk,
                    KeyEventType::Pressed,
                ),
                ControlAction::PasteLast => self.shortcut(
                    ShortcutAction::PasteLastTranscript,
                    ActivationMode::PushToTalk,
                    KeyEventType::Pressed,
                ),
                ControlAction::CancelOwned => {
                    if self.owns_recording && !is_recording_idle() {
                        log::info!("SpeechMike: buttons disarmed, cancelling its recording");
                        force_cancel_recording(self.app);
                    }
                    self.owns_recording = false;
                }
            }
        }

        fn shortcut(&self, action: ShortcutAction, mode: ActivationMode, event: KeyEventType) {
            handle_shortcut_event(self.app, &action, &mode, event);
        }
    }

    fn log_status(status: Status) {
        match status {
            Status::Connected => log::info!("SpeechMike: connected"),
            Status::Waiting => log::info!("SpeechMike: waiting for a device"),
            Status::Disconnected => log::info!("SpeechMike: disconnected"),
            Status::MultipleCandidates => {
                log::warn!("SpeechMike: several devices found, plug in only one")
            }
            Status::EnumerationFailed => log::warn!("SpeechMike: could not list the HID devices"),
            Status::OpenFailed => log::warn!("SpeechMike: could not open the device"),
            Status::IdentificationFailed => {
                log::warn!("SpeechMike: could not read the device code")
            }
            Status::DifferentModel(code) => {
                log::warn!("SpeechMike: unsupported model (device code {code})")
            }
            Status::ModeReadFailed => log::warn!("SpeechMike: could not read the event mode"),
            Status::DifferentMode(mode) => log::warn!(
                "SpeechMike: event mode {mode}, Plumed needs mode 0 (Dragon or SpeechExec may have changed it)"
            ),
        }
    }
}
