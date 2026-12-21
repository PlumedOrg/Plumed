use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PasteMethod {
    #[default]
    #[serde(alias = "CtrlV")]
    CtrlV,
    #[serde(alias = "CtrlShiftV")]
    CtrlShiftV,
    #[serde(alias = "Direct")]
    Direct,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppSettings {
    pub record_shortcut: String,
    pub last_transcript_shortcut: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<String>,
    pub record_mode: String, // "hold_or_toggle" | "push_to_talk" | "toggle_to_talk"
    pub overlay_mode: String, // "hidden" | "recording" | "always"
    pub overlay_position: String, // "top" | "bottom"
    pub copy_to_clipboard: bool, // Keeps transcription in clipboard after recording finishes
    pub paste_method: PasteMethod,
    pub auto_insert: bool,
    pub persist_history: bool, // Persists last 5 transcriptions to disk
    pub language: String,      // UI language code (e.g., "en", "fr")
    pub sound_enabled: bool,
    pub sound_volume: u8,
    pub lower_output_while_recording: bool,
    pub output_volume_while_recording: u8,
    pub cancel_shortcut: String,
    // Plumed fork: the old default cancel shortcuts (escape, ctrl+backspace)
    // were moved to c once (see `migrate_cancel_shortcut_default`). Never
    // exported.
    pub cancel_shortcut_c_migrated: bool,
    pub mic_id: Option<String>,
    pub mic_label: Option<String>, // Persisted so the disconnected-mic UI can still show a friendly name
    pub log_level: String,         // "info" | "debug" | "trace" | "warn" | "error"
    // Debug aid: keep the recorded WAV files in the system temp dir after
    // transcription instead of deleting them.
    pub keep_recordings: bool,
    pub show_in_dock: bool,
    pub streaming_preview: bool,
    pub overlay_size: String, // "small" | "medium" | "large"
    pub streaming_text_width: u32,
    pub streaming_font_size: u32,
    pub streaming_max_lines: u32,
    pub result_panel_mode: String, // "off" | "all"
    pub result_panel_duration_secs: u64,
    pub remove_hesitations: bool,
    // Linux only. Persists the user's dismissal of `WaylandModeNotice`
    // so the onboarding banner does not reappear on next launch.
    pub wayland_notice_dismissed: bool,
    // Linux only. Persists the user's dismissal of the Wayland clipboard
    // fallback onboarding card (manual Ctrl+V hint when auto-paste fails).
    pub wayland_clipboard_fallback_dismissed: bool,
    // Refuses `plumed import` from the CLI, on by default (Plumed fork): any
    // program running as the user could otherwise replace the settings. Never
    // exported, so a settings file cannot flip it. Settings files saved before
    // keep their value (every field is written on save).
    pub block_cli_import: bool,
    // Plumed fork: re-transcribe short dictations behind the previous one (RAM only).
    pub short_dictation_context: bool,
    // Plumed fork: pauses longer than 1 s shortened to 1 s before final
    // transcription (`audio::pause_shortening`).
    pub shorten_pauses: bool,
    // Plumed fork: playback speed (pitch kept) of the audio before the final
    // transcription, in percent: 75 plays it at 75% of its speed (25% slower),
    // 100 leaves it alone. Replaces the `slow_down_audio` switch (speed 0.8),
    // whose saved value is ignored.
    pub audio_speed_percent: u32,
    // Plumed fork: the old default speed (60) was moved to 80 once (see
    // `migrate_audio_speed_default`). Never exported.
    pub audio_speed_80_migrated: bool,
    // Plumed fork: opt-in backup of the meeting in progress (audio, text,
    // metadata), in the temporary folder or, when persistent, in the app data
    // folder. Never exported: a settings file cannot start saving meetings.
    pub meeting_backup_audio: bool,
    pub meeting_backup_text: bool,
    pub meeting_backup_metadata: bool,
    pub meeting_backup_persistent: bool,
    // Plumed fork: phone microphone through a ParakeetWeb relay. Never exported,
    // so a settings file cannot redirect dictation audio to another server.
    pub remote_mic_enabled: bool,
    pub remote_mic_url: String,
    // Plumed fork: app version on which the user answered the startup question
    // "use your phone as microphone?" (asked when no microphone is found).
    // Empty means never answered. Never exported.
    pub remote_mic_prompt_version: String,
    // Plumed fork: opt-in anonymous usage statistics (see `telemetry`).
    // `telemetry_asked` records that the consent dialog was answered, either
    // way. Never exported, so a settings file cannot turn telemetry on.
    pub telemetry_enabled: bool,
    pub telemetry_asked: bool,
    // Plumed fork: look for a newer signed medical data set at startup (only
    // asks, never downloads without a click), and the version the user chose
    // to skip. `medical_data_update_asked` records that the user answered the
    // first launch question (or used the toggle): no check runs before. Never
    // exported, so a settings file cannot turn the network check on.
    pub medical_data_update_check: bool,
    pub medical_data_skipped_version: String,
    pub medical_data_update_asked: bool,
    // Plumed fork: the dictation rules version the user chose to skip (the
    // same check covers them, see `medical::data_update`). Never exported.
    pub dictation_rules_skipped_version: String,
    // Plumed fork: which app releases the updater follows (see `app_update`).
    // Never exported, so a settings file cannot change it.
    pub app_update_channel: crate::app_update::UpdateChannel,
    // Plumed fork: `app_update_channel_asked` records that the user chose a
    // channel (startup wizard or Settings > Online). Never exported.
    pub app_update_channel_asked: bool,
    // Plumed fork: the app version whose update popup the user chose to skip
    // ("Skip this version"); the sidebar button still offers it. Never exported.
    pub app_update_skipped_version: String,
    // Plumed fork: SHA-256 (hex) of the administrator preset last applied
    // (`admin::preset`), so each version of the preset is applied once per
    // user. Never exported.
    pub admin_preset_applied: String,
    // Plumed fork: watch for a Philips SpeechMike and act on its buttons
    // (`speechmike`, Windows only), on by default. Turned off when another
    // dictation program (Dragon, SpeechExec) already handles them. Never
    // exported (depends on the computer).
    pub speechmike_enabled: bool,
    // Plumed fork: record the speech decoder's hypotheses for the
    // history's "Decoding details" (`engine::decoding_details`), off by
    // default. Kept in memory with their transcript only. Never exported.
    pub decoding_details: bool,
    // Plumed fork: the Tutorial page. `tutorial_opened` makes it the landing
    // page on the first launch only; `tutorial_completed` is set by "J'ai
    // terminé le tutoriel" and is the one boolean the opt-in usage statistics
    // carry. Never exported.
    pub tutorial_opened: bool,
    pub tutorial_completed: bool,
    // Plumed fork: OpenAI-compatible transcription API on 127.0.0.1 (see
    // `local_api`), off by default. New key names on purpose: Murmure's old
    // `api_enabled` stays ignored, so a migrated settings file cannot open the
    // port. The bearer token is generated on first use. Never exported.
    pub local_api_enabled: bool,
    pub local_api_port: u16,
    pub local_api_token: String,
    pub theme: String,
}

/// Plumed: new installs type the text (Direct), which needs no clipboard and
/// works in every application. Wayland keeps Ctrl+V: Direct is experimental
/// there (keyboard layout detection can fail). Existing settings files keep
/// their value, `paste_method` is always saved.
/// Plumed fork: default of `audio_speed_percent`.
pub const DEFAULT_AUDIO_SPEED_PERCENT: u32 = 80;
/// Plumed fork: slowest `audio_speed_percent` accepted (the audio lasts four times as long).
pub const MIN_AUDIO_SPEED_PERCENT: u32 = 25;

fn default_paste_method(is_wayland: bool) -> PasteMethod {
    match is_wayland {
        true => PasteMethod::CtrlV,
        false => PasteMethod::Direct,
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            record_shortcut: "ctrl+space".to_string(),
            last_transcript_shortcut: "ctrl+shift+space".to_string(),
            dictionary: Vec::new(),
            // Wayland CLI mode binds shortcuts at the OS level, so Murmure receives no key-release events. Push-to-talk and the hybrid mode are impossible.
            record_mode: {
                #[cfg(target_os = "linux")]
                {
                    if crate::utils::platform::is_wayland_session() {
                        "toggle_to_talk".to_string()
                    } else {
                        "hold_or_toggle".to_string()
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    "hold_or_toggle".to_string()
                }
            },
            // gtk-layer-shell handles focus/positioning only on wlr-layer-shell
            // compositors. Mutter (GNOME) and Muffin (Cinnamon) lack it, so the
            // Tauri fallback misplaces the overlay and steals focus there.
            overlay_mode: {
                #[cfg(target_os = "linux")]
                {
                    if crate::utils::platform::is_wayland_session()
                        && (!crate::utils::platform::is_portal_reliable_desktop()
                            || !crate::overlay::layer_shell::is_available())
                    {
                        "hidden".to_string()
                    } else {
                        "recording".to_string()
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    "recording".to_string()
                }
            },
            overlay_position: "bottom".to_string(),
            // Default to true on Wayland so transcriptions remain accessible
            // via manual Ctrl+V when enigo's key injection cannot reach native
            // Wayland apps. Users remain free to disable it.
            copy_to_clipboard: {
                #[cfg(target_os = "linux")]
                {
                    crate::utils::platform::is_wayland_session()
                }
                #[cfg(not(target_os = "linux"))]
                {
                    false
                }
            },
            paste_method: default_paste_method(crate::utils::platform::is_wayland_session()),
            auto_insert: true,
            persist_history: false,
            language: "default".to_string(),
            sound_enabled: true,
            sound_volume: 50,
            lower_output_while_recording: false,
            output_volume_while_recording: 50,
            cancel_shortcut: "c".to_string(),
            cancel_shortcut_c_migrated: true,
            mic_id: None,
            mic_label: None,
            log_level: "info".to_string(),
            keep_recordings: false,
            show_in_dock: true,
            streaming_preview: false,
            overlay_size: "small".to_string(),
            streaming_text_width: 450,
            streaming_font_size: 11,
            streaming_max_lines: 5,
            result_panel_mode: "all".to_string(),
            result_panel_duration_secs: 2,
            remove_hesitations: true,
            wayland_notice_dismissed: false,
            wayland_clipboard_fallback_dismissed: false,
            block_cli_import: true,
            short_dictation_context: true,
            shorten_pauses: true,
            audio_speed_percent: DEFAULT_AUDIO_SPEED_PERCENT,
            audio_speed_80_migrated: true,
            meeting_backup_audio: false,
            meeting_backup_text: false,
            meeting_backup_metadata: false,
            meeting_backup_persistent: false,
            remote_mic_enabled: false,
            remote_mic_url: crate::remote_mic::client::DEFAULT_RELAY.to_string(),
            remote_mic_prompt_version: String::new(),
            telemetry_enabled: false,
            telemetry_asked: false,
            medical_data_update_check: false,
            medical_data_skipped_version: String::new(),
            medical_data_update_asked: false,
            dictation_rules_skipped_version: String::new(),
            app_update_channel: Default::default(),
            app_update_channel_asked: false,
            app_update_skipped_version: String::new(),
            admin_preset_applied: String::new(),
            speechmike_enabled: true,
            decoding_details: false,
            tutorial_opened: false,
            tutorial_completed: false,
            local_api_enabled: false,
            local_api_port: 4800,
            local_api_token: String::new(),
            theme: "dark".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_installs_block_cli_import_but_saved_settings_keep_their_value() {
        assert!(AppSettings::default().block_cli_import);
        let saved: AppSettings = serde_json::from_str(r#"{"block_cli_import":false}"#).unwrap();
        assert!(!saved.block_cli_import);
    }

    #[test]
    fn new_installs_remove_hesitations_but_saved_settings_keep_their_value() {
        assert!(AppSettings::default().remove_hesitations);
        let saved: AppSettings = serde_json::from_str(r#"{"remove_hesitations":false}"#).unwrap();
        assert!(!saved.remove_hesitations);
    }

    #[test]
    fn empty_shortcut_survives_serde_round_trip() {
        let settings = AppSettings {
            record_shortcut: String::new(),
            ..Default::default()
        };

        let json = serde_json::to_string(&settings).unwrap();
        let parsed: AppSettings = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.record_shortcut, "");
    }

    #[test]
    fn new_installs_type_the_text_except_on_wayland() {
        assert_eq!(default_paste_method(false), PasteMethod::Direct);
        assert_eq!(default_paste_method(true), PasteMethod::CtrlV);
    }

    #[test]
    fn settings_with_the_removed_onboarding_checklist_still_load() {
        let parsed: AppSettings = serde_json::from_str(
            r#"{"sound_volume":42,"onboarding":{"used_home_shortcut":true,"congrats_dismissed":true}}"#,
        )
        .unwrap();
        assert_eq!(parsed.sound_volume, 42);
    }

    #[test]
    fn settings_saved_before_the_wizard_and_tutorial_load_as_not_answered() {
        let parsed: AppSettings = serde_json::from_str(r#"{"sound_volume":42}"#).unwrap();
        assert!(!parsed.app_update_channel_asked);
        assert!(!parsed.tutorial_opened);
        assert!(!parsed.tutorial_completed);
    }

    #[test]
    fn the_audio_is_slowed_to_80_percent_unless_saved_otherwise() {
        assert_eq!(AppSettings::default().audio_speed_percent, 80);
        // settings of the old switch (on or off) move to the new default
        let old: AppSettings = serde_json::from_str(r#"{"slow_down_audio":false}"#).unwrap();
        assert_eq!(old.audio_speed_percent, 80);
        let saved: AppSettings = serde_json::from_str(r#"{"audio_speed_percent":100}"#).unwrap();
        assert_eq!(saved.audio_speed_percent, 100);
    }

    #[test]
    fn long_pauses_are_shortened_unless_turned_off() {
        assert!(AppSettings::default().shorten_pauses);
        let old: AppSettings = serde_json::from_str(r#"{"sound_volume":42}"#).unwrap();
        assert!(old.shorten_pauses);
        let off: AppSettings = serde_json::from_str(r#"{"shorten_pauses":false}"#).unwrap();
        assert!(!off.shorten_pauses);
    }

    #[test]
    fn the_speechmike_is_watched_unless_turned_off() {
        assert!(AppSettings::default().speechmike_enabled);
        let old: AppSettings = serde_json::from_str(r#"{"sound_volume":42}"#).unwrap();
        assert!(old.speechmike_enabled);
        let off: AppSettings = serde_json::from_str(r#"{"speechmike_enabled":false}"#).unwrap();
        assert!(!off.speechmike_enabled);
    }

    #[test]
    fn new_installs_show_the_final_text_instead_of_the_live_preview() {
        let fresh = AppSettings::default();
        assert!(!fresh.streaming_preview);
        assert_eq!(fresh.result_panel_mode, "all");
        assert_eq!(fresh.result_panel_duration_secs, 2);
        // a saved choice is kept
        let saved: AppSettings =
            serde_json::from_str(r#"{"streaming_preview":true,"result_panel_mode":"off"}"#)
                .unwrap();
        assert!(saved.streaming_preview);
        assert_eq!(saved.result_panel_mode, "off");
    }

    #[test]
    fn saved_paste_method_is_kept() {
        let parsed: AppSettings = serde_json::from_str(r#"{"paste_method":"ctrl_v"}"#).unwrap();
        assert_eq!(parsed.paste_method, PasteMethod::CtrlV);
    }
}
