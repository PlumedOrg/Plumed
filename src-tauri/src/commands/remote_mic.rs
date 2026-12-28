//! Plumed fork: Tauri commands of the remote microphone (phone through a relay).

use crate::remote_mic::client::relay_origins;
use crate::remote_mic::session::{Command, RemoteMicState, Snapshot, StopReason};
use tauri::{command, AppHandle, State};

#[command]
pub fn set_remote_mic_enabled(
    app: AppHandle,
    state: State<'_, RemoteMicState>,
    enabled: bool,
) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::PhoneMic, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.remote_mic_enabled = enabled;
    if !enabled {
        state.send(Command::Stop(StopReason::Disabled));
    }
    crate::settings::save_settings(&app, &s)
}

/// Opens a room on the relay and shows its QR code. Only from an explicit
/// click: the popup's connect button, or the popup opening on a stopped
/// session (the popup itself is always clicked open).
#[command]
pub fn remote_mic_start(app: AppHandle, state: State<'_, RemoteMicState>) -> Result<(), String> {
    let s = crate::settings::load_settings(&app);
    if !s.remote_mic_enabled {
        return Err("PhoneMic is disabled in the settings".to_string());
    }
    state.start(app, relay_origins(&s.remote_mic_url)?)
}

#[command]
pub fn remote_mic_stop(state: State<'_, RemoteMicState>) {
    state.send(Command::Stop(StopReason::Disconnect));
}

/// The user compared the fingerprint shown on both screens. `fingerprint` is
/// the code the UI displayed, so a click never applies to another phone.
#[command]
pub fn remote_mic_confirm(state: State<'_, RemoteMicState>, fingerprint: String, accepted: bool) {
    state.send(Command::Confirm {
        fingerprint,
        accepted,
    });
}

/// Relays tried, in order, for the relay URL `url` (the default one has
/// fallbacks under other domains), so the interface can list them.
#[command]
pub fn get_remote_mic_relays(url: String) -> Result<Vec<String>, String> {
    relay_origins(&url)
}

#[command]
pub fn get_remote_mic_state(state: State<'_, RemoteMicState>) -> Snapshot {
    state.snapshot()
}
