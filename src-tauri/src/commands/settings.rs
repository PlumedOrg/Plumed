use crate::overlay::overlay::{MAX_RESULT_PANEL_SECS, MIN_RESULT_PANEL_SECS};
use crate::settings::AppSettings;
use serde::Serialize;
use tauri::{command, AppHandle, Emitter, Manager};

#[command]
pub fn get_all_settings(app: AppHandle) -> Result<AppSettings, String> {
    Ok(crate::settings::load_settings(&app))
}

/// Plumed fork: the factory settings, so the settings pages show the real
/// defaults in their "Default: ..." lines instead of copies that drift.
#[command]
pub fn get_setting_defaults() -> AppSettings {
    AppSettings::default()
}

/// Plumed fork: the administrator's policy, so the interface hides what it
/// hides and shows locked settings as such (the backend enforces it anyway).
#[command]
pub fn get_admin_policy() -> crate::admin::policy::Policy {
    crate::admin::policy::current().clone()
}

/// Plumed fork: every `policy.json` key with its default value, as JSON, for
/// administrators to start from (Settings > General).
#[command]
pub fn get_policy_template() -> String {
    crate::admin::policy::policy_template()
}

/// Plumed fork: the administrator's icon (policy key `icon`) as a data URL,
/// `None` without one or when the file was refused (logged).
#[command]
pub fn get_admin_icon() -> Option<String> {
    crate::admin::policy::admin_icon().map(str::to_owned)
}

/// Plumed fork: whether this computer is managed by an administrator, shown
/// in Settings > General.
#[derive(Serialize)]
pub struct AdminStatus {
    policy: crate::admin::policy::PolicyStatus,
    preset_applied: bool,
    /// The machine folder where the administrator's files go.
    folder: Option<String>,
    /// Every problem met with the administrator's files (ignored key or
    /// file, refused folder), also logged.
    warnings: Vec<String>,
}

#[command]
pub fn get_admin_status(app: AppHandle) -> AdminStatus {
    let report = crate::admin::policy::policy_report();
    AdminStatus {
        policy: report.status,
        preset_applied: crate::admin::preset::is_applied(&app),
        folder: crate::admin::admin::machine_dir().map(|dir| dir.display().to_string()),
        warnings: report.warnings,
    }
}

#[command]
pub fn get_current_language(app: AppHandle) -> Result<String, String> {
    let s = crate::settings::load_settings(&app);
    Ok(s.language)
}

#[command]
pub fn set_current_language(app: AppHandle, lang: String) -> Result<(), String> {
    const SUPPORTED_LANGUAGES: &[&str] = &["default", "en", "fr", "de", "es", "it", "pt", "pl"];

    if !SUPPORTED_LANGUAGES.contains(&lang.as_str()) {
        return Err(format!("Unsupported language code: {}", lang));
    }

    let mut s = crate::settings::load_settings(&app);
    s.language = lang;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn get_current_mic_id(app: AppHandle) -> Result<Option<String>, String> {
    let s = crate::settings::load_settings(&app);
    Ok(s.mic_id)
}

#[command]
pub fn set_current_mic_id(
    app: AppHandle,
    mic_id: Option<String>,
    mic_label: Option<String>,
) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    log::info!("Microphone selection updated: {:?}", mic_id);
    s.mic_id = mic_id;
    s.mic_label = mic_label;
    crate::settings::save_settings(&app, &s)?;
    Ok(())
}

#[command]
pub fn get_current_mic_label(app: AppHandle) -> Result<Option<String>, String> {
    let s = crate::settings::load_settings(&app);
    Ok(s.mic_label)
}

// Plumed fork: async so a slow device listing (WASAPI, Bluetooth) does not
// hold up the other commands (`command_thread`).
#[command(async)]
pub fn get_mic_list() -> Result<Vec<crate::audio::types::MicInfo>, String> {
    let mic_list = crate::audio::microphone::get_mic_list();
    Ok(mic_list)
}

#[command]
pub fn set_sound_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.sound_enabled = enabled;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_sound_volume(app: AppHandle, percent: u8) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.sound_volume = percent.clamp(
        crate::audio::sound::MIN_SOUND_VOLUME_PERCENT,
        crate::audio::sound::MAX_SOUND_VOLUME_PERCENT,
    );
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_lower_output_while_recording(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.lower_output_while_recording = enabled;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_output_volume_while_recording(app: AppHandle, percent: u8) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.output_volume_while_recording = percent.min(crate::audio::output_volume::MAX_LOWERED_PERCENT);
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_keep_recordings(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::KeptRecordings, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.keep_recordings = enabled;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_block_cli_import(app: AppHandle, enabled: bool) -> Result<(), String> {
    // Plumed fork: unblocking is turning the CLI import on.
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::CliImport, !enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.block_cli_import = enabled;
    crate::settings::save_settings(&app, &s)
}

/// Plumed fork: watch for a Philips SpeechMike (Windows), applied live.
#[command]
pub fn set_speechmike_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::SpeechMike, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.speechmike_enabled = enabled;
    crate::settings::save_settings(&app, &s)?;
    crate::speechmike::set_enabled(enabled);
    Ok(())
}

/// Plumed fork: record the decoder's hypotheses of the next dictations.
#[command]
pub fn set_decoding_details(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::DecodingDetails, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    s.decoding_details = enabled;
    crate::settings::save_settings(&app, &s)?;
    if !enabled {
        crate::history::decoding::clear();
    }
    Ok(())
}

/// Plumed fork: "shorten long pauses" switch.
#[command]
pub fn set_shorten_pauses(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.shorten_pauses = enabled;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_short_dictation_context(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.short_dictation_context = enabled;
    if !enabled {
        app.state::<crate::audio::types::AudioState>()
            .short_context
            .lock()
            .clear();
    }
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_remote_mic_url(app: AppHandle, url: String) -> Result<String, String> {
    let origin = crate::remote_mic::client::origin_of(&url)?;
    crate::admin::policy::current().check_relay(&origin)?;
    let mut s = crate::settings::load_settings(&app);
    s.remote_mic_url = origin.clone();
    crate::settings::save_settings(&app, &s)?;
    Ok(origin)
}

/// Plumed fork: playback speed of the audio before transcription, clamped to
/// 50..=100 (100 is the normal speed). Returns the value saved.
#[command]
pub fn set_audio_speed_percent(app: AppHandle, percent: u32) -> Result<u32, String> {
    let percent = percent.clamp(crate::settings::types::MIN_AUDIO_SPEED_PERCENT, 100);
    let mut s = crate::settings::load_settings(&app);
    s.audio_speed_percent = percent;
    crate::settings::save_settings(&app, &s)?;
    Ok(percent)
}

/// Plumed fork: one of the meeting backup toggles.
#[command]
pub fn set_meeting_backup(app: AppHandle, part: String, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::MeetingBackup, enabled)?;
    let mut s = crate::settings::load_settings(&app);
    let field = match part.as_str() {
        "audio" => &mut s.meeting_backup_audio,
        "text" => &mut s.meeting_backup_text,
        "metadata" => &mut s.meeting_backup_metadata,
        "persistent" => &mut s.meeting_backup_persistent,
        _ => return Err(format!("unknown meeting backup part {part:?}")),
    };
    *field = enabled;
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_remove_hesitations(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.remove_hesitations = enabled;
    crate::settings::save_settings(&app, &s)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ResultPanelSettings {
    duration_secs: u64,
}

fn emit_result_panel_duration(app: &AppHandle, duration_secs: u64) {
    if let Some(window) = app.get_webview_window("recording_overlay") {
        let payload = ResultPanelSettings { duration_secs };
        let _ = window.emit("result-panel-settings-changed", &payload);
    }
}

#[command]
pub fn set_result_panel_mode(app: AppHandle, mode: String) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.result_panel_mode = crate::settings::normalize_result_panel_mode(&mode).to_string();
    crate::settings::save_settings(&app, &s)
}

#[command]
pub fn set_result_panel_duration(app: AppHandle, secs: u64) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.result_panel_duration_secs = secs.clamp(MIN_RESULT_PANEL_SECS, MAX_RESULT_PANEL_SECS);
    let res = crate::settings::save_settings(&app, &s);
    emit_result_panel_duration(&app, s.result_panel_duration_secs);
    res
}

#[command]
pub fn get_recordings_dir(app: AppHandle) -> Result<String, String> {
    crate::audio::helpers::ensure_recordings_dir(&app)
        .map(|dir| dir.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}

#[command]
pub fn set_log_level(app: AppHandle, level: String) -> Result<(), String> {
    let valid_levels = ["off", "error", "warn", "info", "debug", "trace"];
    if !valid_levels.contains(&level.to_lowercase().as_str()) {
        return Err(format!("Invalid log level: {}", level));
    }
    // Plumed fork: debug and trace logs can quote dictated words.
    crate::admin::policy::current().check_turn_on(
        crate::admin::policy::Feature::DebugLogs,
        crate::admin::policy::is_verbose_log_level(&level),
    )?;

    let mut s = crate::settings::load_settings(&app);
    s.log_level = level.clone();
    crate::settings::save_settings(&app, &s)?;

    if let Ok(level_filter) = std::str::FromStr::from_str(&level) {
        log::set_max_level(level_filter);
    }

    Ok(())
}

#[command]
pub fn set_theme(app: AppHandle, theme: String) -> Result<(), String> {
    const SUPPORTED_THEMES: &[&str] = &["system", "dark", "light"];

    if !SUPPORTED_THEMES.contains(&theme.as_str()) {
        return Err(format!("Unsupported theme: {}", theme));
    }

    let mut s = crate::settings::load_settings(&app);
    s.theme = theme;
    crate::settings::save_settings(&app, &s)?;
    crate::utils::window_theme::apply_main_window_theme(&app, &s.theme);
    let _ = app.emit("theme-changed", &s.theme);
    Ok(())
}

#[command]
pub fn set_show_in_dock(app: AppHandle, show: bool) -> Result<(), String> {
    let mut s = crate::settings::load_settings(&app);
    s.show_in_dock = show;
    crate::settings::save_settings(&app, &s)
}

/// Plumed: factory reset (Settings > Import / export), then a restart so every
/// module reloads the reset files. `include_lists` also forgets the user's
/// lists, the downloaded medical data, the history and the local statistics.
#[command]
pub async fn reset_settings(app: AppHandle, include_lists: bool) -> Result<(), String> {
    crate::settings::reset::reset(&app, include_lists).await?;
    app.restart()
}
