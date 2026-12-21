//! Plumed fork: `policy.json`, the administrator's locks. Unlike the preset
//! (defaults a user can change), a policy is enforced by the backend: a
//! forbidden feature stays off whatever the settings file or a command says,
//! the update channel can be pinned, and pages or settings tabs hidden. It
//! never turns a feature on, the one exception being `health_endpoint`,
//! which adds a route to the local API the user turned on. It can impose
//! where an allowed feature connects (`phone_mic_relay`, `update_mirror`)
//! which speech model runs (`model_folder`) and which rules sets are
//! installed (`rules_folder`).

use super::admin::{check_trusted, machine_dir, problems, read_trusted, report, AdminFileError};
use super::policy_keys;
use crate::app_update::UpdateChannel;
use crate::settings::{self, AppSettings, PasteMethod};
use log::{warn, Level};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::OnceLock;
use tauri::AppHandle;

pub const POLICY_FILE: &str = "policy.json";

/// Error of a command refused by the policy (translated by the frontend).
pub const LOCKED: &str = "Locked by the administrator (policy.json)";

/// Pages the policy can hide (Dicter, the settings and the bug report stay).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Tutorial,
    Meeting,
    Corrections,
}

/// Settings tabs the policy can hide, named like their URL hash. General
/// stays, so the settings page is never empty, and so does About (author,
/// credits, licenses).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SettingsTab {
    Shortcuts,
    Audio,
    Online,
    Model,
    Overlay,
    ImportExport,
    Advanced,
    Faq,
    Logs,
}

/// How often the usage statistics of users who opted in may be sent. The
/// refusal has a long name on purpose: the statistics are how the developer
/// learns how much and how Plumed is used, so turning them off for a whole
/// institution should be a deliberate choice.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryFrequency {
    #[default]
    Daily,
    Weekly,
    #[serde(rename = "no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics")]
    Never,
}

impl TelemetryFrequency {
    /// Days between two sends, `None` when nothing may be sent.
    pub fn days_between_sends(self) -> Option<i64> {
        match self {
            Self::Daily => Some(1),
            Self::Weekly => Some(7),
            Self::Never => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Never => "never",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Pinned update channel, the user cannot change it.
    #[serde(default)]
    pub app_update_channel: Option<UpdateChannel>,
    /// How often usage statistics may be sent (users still opt in).
    #[serde(default)]
    pub telemetry: TelemetryFrequency,
    #[serde(default = "allowed")]
    pub allow_phone_mic: bool,
    #[serde(default = "allowed")]
    pub allow_local_api: bool,
    #[serde(default = "allowed")]
    pub allow_medical_data_updates: bool,
    #[serde(default = "allowed")]
    pub allow_cli_import: bool,
    /// Every `plumed` command (control flags, import, transcribe, serve);
    /// `--help`, `--version` and `--hidden` are not commands.
    #[serde(default = "allowed")]
    pub allow_command_line: bool,
    /// Watch for a Philips SpeechMike (Windows). Off when another dictation
    /// program (Dragon, SpeechExec) already handles its buttons.
    #[serde(default = "allowed")]
    pub allow_speechmike: bool,
    /// Debug and trace logs, which can quote dictated words. Forbidden: the
    /// log level is capped at info.
    #[serde(default = "allowed")]
    pub allow_debug_logs: bool,
    /// Saving the last transcriptions to disk (`persist_history`).
    #[serde(default = "allowed")]
    pub allow_saved_history: bool,
    /// Keeping the audio recordings after transcription (`keep_recordings`).
    #[serde(default = "allowed")]
    pub allow_kept_recordings: bool,
    /// The Réunion crash backup (`meeting_backup_*`). Forbidden: existing
    /// backups are deleted at launch.
    #[serde(default = "allowed")]
    pub allow_meeting_backup: bool,
    /// Leaving the transcript in the clipboard (`copy_to_clipboard`).
    #[serde(default = "allowed")]
    pub allow_clipboard_copy: bool,
    /// Recording the speech decoder's hypotheses for the history's
    /// "Decoding details" (`decoding_details`, memory only).
    #[serde(default = "allowed")]
    pub allow_decoding_details: bool,
    /// Pinned text insertion method (`direct` types the text without the
    /// clipboard).
    #[serde(default)]
    pub paste_method: Option<PasteMethod>,
    #[serde(default)]
    pub hidden_pages: Vec<Page>,
    #[serde(default)]
    pub hidden_settings_tabs: Vec<SettingsTab>,
    /// Serve the keyless `GET /api/health` on the local API, for a
    /// supervision tool. Off by default (it would let any web page detect
    /// Plumed) and in the strictest policy.
    #[serde(default)]
    pub health_endpoint: bool,
    /// PhoneMic relay every user must use (an origin, normalized by
    /// `parse`), for an institution running its own. PhoneMic itself stays
    /// off until the user turns it on (or `allow_phone_mic` forbids it).
    #[serde(default)]
    pub phone_mic_relay: Option<String>,
    /// The institution's mirror of the Plumed relay routes (`/releases/...`,
    /// `/models/...`, `/healthz`), used instead of GitHub, Hugging Face and
    /// the Plumed relays for app updates, rules and model downloads. An
    /// https URL, possibly with a path prefix, normalized by `parse`.
    #[serde(default)]
    pub update_mirror: Option<String>,
    /// Absolute path of a speech model the administrator installed
    /// (`model::admin_model`): used instead of any downloaded model, and
    /// model downloads, switches and deletions are locked.
    #[serde(default)]
    pub model_folder: Option<String>,
    /// Accept a `model_folder` matching no Plumed catalog model.
    #[serde(default)]
    pub allow_non_plumed_models: bool,
    /// Absolute path of a folder holding the published files of signed rules
    /// sets, installed at launch (`data_update::install_admin_folder`). The
    /// online rules check and the user's offline install are locked.
    #[serde(default)]
    pub rules_folder: Option<String>,
    /// Branding (locks nothing): the institution's name, shown in the
    /// sidebar header and Settings > General. Trimmed, 1 to 80 characters.
    #[serde(default)]
    pub institution_name: Option<String>,
    /// Branding: absolute path of a PNG, JPEG, WebP or SVG replacing the
    /// sidebar logo, served by `get_admin_icon` ([`admin_icon`]).
    #[serde(default)]
    pub icon: Option<String>,
    /// Branding: the interface's primary color, `#rrggbb`.
    #[serde(default)]
    pub primary_color: Option<String>,
}

fn allowed() -> bool {
    true
}

impl Default for Policy {
    /// No policy: nothing locked, nothing hidden.
    fn default() -> Self {
        Self {
            app_update_channel: None,
            telemetry: TelemetryFrequency::Daily,
            allow_phone_mic: true,
            allow_local_api: true,
            allow_medical_data_updates: true,
            allow_cli_import: true,
            allow_command_line: true,
            allow_speechmike: true,
            allow_debug_logs: true,
            allow_saved_history: true,
            allow_kept_recordings: true,
            allow_meeting_backup: true,
            allow_clipboard_copy: true,
            allow_decoding_details: true,
            paste_method: None,
            hidden_pages: Vec::new(),
            hidden_settings_tabs: Vec::new(),
            health_endpoint: false,
            phone_mic_relay: None,
            update_mirror: None,
            model_folder: None,
            allow_non_plumed_models: false,
            rules_folder: None,
            institution_name: None,
            icon: None,
            primary_color: None,
        }
    }
}

/// A feature the policy can forbid.
#[derive(Clone, Copy, Debug)]
pub enum Feature {
    Telemetry,
    PhoneMic,
    LocalApi,
    MedicalDataUpdates,
    CliImport,
    CommandLine,
    SpeechMike,
    DebugLogs,
    SavedHistory,
    KeptRecordings,
    MeetingBackup,
    ClipboardCopy,
    DecodingDetails,
}

impl Policy {
    /// Applied when the administrator's file is unreadable: every feature
    /// the policy can forbid is forbidden, nothing else is changed.
    fn strictest() -> Self {
        Self {
            telemetry: TelemetryFrequency::Never,
            allow_phone_mic: false,
            allow_local_api: false,
            allow_medical_data_updates: false,
            allow_cli_import: false,
            allow_command_line: false,
            allow_speechmike: false,
            allow_debug_logs: false,
            allow_saved_history: false,
            allow_kept_recordings: false,
            allow_meeting_backup: false,
            allow_clipboard_copy: false,
            allow_decoding_details: false,
            ..Self::default()
        }
    }

    pub fn allows(&self, feature: Feature) -> bool {
        match feature {
            Feature::Telemetry => self.telemetry != TelemetryFrequency::Never,
            Feature::PhoneMic => self.allow_phone_mic,
            Feature::LocalApi => self.allow_local_api,
            // The administrator's folder replaces the online check.
            Feature::MedicalDataUpdates => {
                self.allow_medical_data_updates && self.rules_folder.is_none()
            }
            Feature::CliImport => self.allow_cli_import && self.allow_command_line,
            Feature::CommandLine => self.allow_command_line,
            Feature::SpeechMike => self.allow_speechmike,
            Feature::DebugLogs => self.allow_debug_logs,
            Feature::SavedHistory => self.allow_saved_history,
            Feature::KeptRecordings => self.allow_kept_recordings,
            Feature::MeetingBackup => self.allow_meeting_backup,
            Feature::ClipboardCopy => self.allow_clipboard_copy,
            Feature::DecodingDetails => self.allow_decoding_details,
        }
    }

    pub fn hides(&self, page: Page) -> bool {
        self.hidden_pages.contains(&page)
    }

    /// Refuses turning on a forbidden feature (turning off always works).
    pub fn check_turn_on(&self, feature: Feature, turning_on: bool) -> Result<(), String> {
        match turning_on && !self.allows(feature) {
            true => Err(LOCKED.to_string()),
            false => Ok(()),
        }
    }

    /// Refuses a parsed `plumed` command when `allow_command_line` is false
    /// (no command, such as a plain launch or `--hidden`, always passes).
    pub fn check_command<T>(&self, parsed: Result<Option<T>, String>) -> Result<Option<T>, String> {
        match parsed {
            Ok(Some(_)) if !self.allows(Feature::CommandLine) => Err(format!(
                "{LOCKED}: the plumed command line is turned off (allow_command_line)"
            )),
            other => other,
        }
    }

    /// Refuses the user's own install of rules files while the administrator
    /// imposes a rules folder.
    pub fn check_rules_install(&self) -> Result<(), String> {
        match self.rules_folder {
            Some(_) => Err(LOCKED.to_string()),
            None => Ok(()),
        }
    }

    /// Refuses another channel than the pinned one.
    pub fn check_channel(&self, channel: UpdateChannel) -> Result<(), String> {
        match self.app_update_channel {
            Some(pinned) if pinned != channel => Err(LOCKED.to_string()),
            _ => Ok(()),
        }
    }

    /// Refuses another insertion than the pinned method (`auto_insert` off,
    /// the "none" method, counts as another).
    pub fn check_paste_method(
        &self,
        method: &PasteMethod,
        auto_insert: bool,
    ) -> Result<(), String> {
        match &self.paste_method {
            Some(pinned) if pinned != method || !auto_insert => Err(LOCKED.to_string()),
            _ => Ok(()),
        }
    }

    /// `level` capped at info when debug logs are forbidden.
    pub fn cap_log_level(&self, level: log::LevelFilter) -> log::LevelFilter {
        match self.allow_debug_logs {
            true => level,
            false => level.min(log::LevelFilter::Info),
        }
    }

    /// Refuses another PhoneMic relay than the imposed one (`origin` is
    /// normalized by `origin_of`).
    pub fn check_relay(&self, origin: &str) -> Result<(), String> {
        match &self.phone_mic_relay {
            Some(imposed) if imposed != origin => Err(LOCKED.to_string()),
            _ => Ok(()),
        }
    }

    /// Brings `settings` in line with the policy, the questions about locked
    /// features counting as answered. Returns whether anything changed.
    pub fn enforce(&self, settings: &mut AppSettings) -> bool {
        let before = serde_json::to_value(&*settings).ok();
        if !self.allows(Feature::Telemetry) {
            settings.telemetry_enabled = false;
            settings.telemetry_asked = true;
        }
        if !self.allow_phone_mic {
            settings.remote_mic_enabled = false;
        }
        if !self.allow_local_api {
            settings.local_api_enabled = false;
        }
        if !self.allows(Feature::MedicalDataUpdates) {
            settings.medical_data_update_check = false;
            settings.medical_data_update_asked = true;
        }
        if !self.allows(Feature::CliImport) {
            settings.block_cli_import = true;
        }
        if !self.allow_speechmike {
            settings.speechmike_enabled = false;
        }
        if !self.allow_debug_logs && is_verbose_log_level(&settings.log_level) {
            settings.log_level = "info".to_owned();
        }
        if !self.allow_saved_history {
            settings.persist_history = false;
        }
        if !self.allow_kept_recordings {
            settings.keep_recordings = false;
        }
        if !self.allow_meeting_backup {
            settings.meeting_backup_audio = false;
            settings.meeting_backup_text = false;
            settings.meeting_backup_metadata = false;
            settings.meeting_backup_persistent = false;
        }
        if !self.allow_clipboard_copy {
            settings.copy_to_clipboard = false;
        }
        if !self.allow_decoding_details {
            settings.decoding_details = false;
        }
        if let Some(method) = &self.paste_method {
            settings.paste_method = method.clone();
            settings.auto_insert = true;
        }
        if let Some(channel) = self.app_update_channel {
            settings.app_update_channel = channel;
            settings.app_update_channel_asked = true;
        }
        if let Some(relay) = &self.phone_mic_relay {
            settings.remote_mic_url = relay.clone();
        }
        before != serde_json::to_value(&*settings).ok()
    }
}

/// Debug and trace, the levels whose lines can quote dictated words.
pub fn is_verbose_log_level(level: &str) -> bool {
    matches!(level.to_ascii_lowercase().as_str(), "debug" | "trace")
}

/// Parses the administrator's file, with the warnings about keys it
/// ignores. Unknown keys and values are errors, so a typo never silently
/// leaves a feature allowed; keys of older Plumed versions are migrated
/// ([`policy_keys`]), so an update never breaks a file that worked.
pub fn parse(content: &str) -> Result<(Policy, Vec<String>), String> {
    let mut keys: Map<String, Value> = serde_json::from_str(content).map_err(|e| e.to_string())?;
    let mut warnings = policy_keys::migrate(&mut keys)?;
    policy_keys::check_known(&keys)?;
    let mut policy = typed(keys)?;
    if let Some(relay) = &policy.phone_mic_relay {
        let origin = crate::remote_mic::client::origin_of(relay)
            .map_err(|e| format!("phone_mic_relay: {e}"))?;
        policy.phone_mic_relay = Some(origin);
    }
    if let Some(mirror) = &policy.update_mirror {
        policy.update_mirror = Some(mirror_base(mirror)?);
    }
    for (key, path) in [
        ("model_folder", &policy.model_folder),
        ("rules_folder", &policy.rules_folder),
        ("icon", &policy.icon),
    ] {
        if let Some(path) = path {
            check_absolute_path(key, path)?;
        }
    }
    no_duplicates("hidden_pages", &policy.hidden_pages)?;
    no_duplicates("hidden_settings_tabs", &policy.hidden_settings_tabs)?;
    if let Some(name) = &policy.institution_name {
        policy.institution_name = Some(institution_name(name)?);
    }
    if let Some(icon) = &policy.icon {
        if icon_mime(icon).is_none() {
            return Err("icon: must be a .png, .jpg, .jpeg, .webp or .svg file".to_owned());
        }
    }
    if let Some(color) = &policy.primary_color {
        let hex = color.strip_prefix('#').unwrap_or_default();
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("primary_color: must be #rrggbb".to_owned());
        }
    }
    warnings.extend(ineffective_keys(&policy));
    Ok((policy, warnings))
}

/// The policy of known keys, an error naming the key whose value is wrong.
fn typed(keys: Map<String, Value>) -> Result<Policy, String> {
    let error = |key: &str, e: serde_json::Error| {
        let e = e.to_string();
        match e.starts_with("unknown variant") {
            true => format!("{key}: {e}: {}", policy_keys::newer_or_typo()),
            false => format!("{key}: {e}"),
        }
    };
    for (key, value) in &keys {
        let alone = Map::from_iter([(key.clone(), value.clone())]);
        if let Err(e) = serde_json::from_value::<Policy>(Value::Object(alone)) {
            return Err(error(key, e));
        }
    }
    serde_json::from_value(Value::Object(keys)).map_err(|e| e.to_string())
}

/// An absolute path, with no control or bidi character (which could make a
/// logged or displayed path read as another one).
fn check_absolute_path(key: &str, path: &str) -> Result<(), String> {
    if crate::utils::user_text::has_unsafe_chars(path) {
        return Err(format!("{key}: control or bidi characters are not allowed"));
    }
    match std::path::Path::new(path).is_absolute() {
        true => Ok(()),
        false => Err(format!("{key}: must be an absolute path")),
    }
}

/// Refuses a list naming an entry twice: likely a typo for another entry.
fn no_duplicates<T: PartialEq + std::fmt::Debug>(key: &str, items: &[T]) -> Result<(), String> {
    for (i, item) in items.iter().enumerate() {
        if items[..i].contains(item) {
            return Err(format!("{key}: {item:?} listed twice"));
        }
    }
    Ok(())
}

/// Warnings about valid keys another key makes useless, so an administrator
/// learns the file does not do what they meant.
fn ineffective_keys(policy: &Policy) -> Vec<String> {
    let ignored = |key: &str, why: &str| format!("Administrator policy: {key} ignored ({why})");
    let mut warnings = Vec::new();
    if policy.allow_non_plumed_models && policy.model_folder.is_none() {
        warnings.push(ignored("allow_non_plumed_models", "no model_folder"));
    }
    if policy.health_endpoint && !policy.allow_local_api {
        warnings.push(ignored("health_endpoint", "allow_local_api is false"));
    }
    if policy.phone_mic_relay.is_some() && !policy.allow_phone_mic {
        warnings.push(ignored("phone_mic_relay", "allow_phone_mic is false"));
    }
    warnings
}

/// Every key of `policy.json` with its value when absent (locks nothing),
/// for administrators to start from: copied by Settings > General.
pub fn policy_template() -> String {
    serde_json::to_string_pretty(&Policy::default()).expect("a policy always serializes")
}

/// The institution's name, trimmed: 1 to 80 characters, no control or bidi
/// character, not a leftover `TODO` placeholder.
fn institution_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err("institution_name: must not be empty".to_owned()),
        81.. => Err("institution_name: at most 80 characters".to_owned()),
        _ if crate::utils::user_text::has_unsafe_chars(name) => {
            Err("institution_name: control or bidi characters are not allowed".to_owned())
        }
        // The documented template's placeholder, left in by mistake.
        _ if name.starts_with("TODO") => {
            Err("institution_name: replace the TODO placeholder".to_owned())
        }
        _ => Ok(name.to_owned()),
    }
}

/// Largest icon file accepted.
const MAX_ICON_SIZE: u64 = 1024 * 1024;

/// The MIME type of an icon, from its extension.
fn icon_mime(path: &str) -> Option<&'static str> {
    let extension = std::path::Path::new(path)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// Whether `bytes` look like an image of type `mime`: magic bytes for PNG,
/// JPEG and WebP, an `<svg` or `<?xml` start (after a BOM and whitespace)
/// for SVG.
fn icon_bytes_valid(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "image/webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "image/svg+xml" => {
            let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            let start = text.trim_ascii_start();
            start.starts_with(b"<svg") || start.starts_with(b"<?xml")
        }
        _ => false,
    }
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    use base64::Engine;
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// Reads the icon an `icon` path names: the file must be the administrator's
/// (same trust check as `policy.json`), at most 1 MiB, and look like its
/// extension says.
fn read_icon(path: &str) -> Result<String, String> {
    let mime = icon_mime(path).ok_or("unsupported extension")?;
    let path = std::path::Path::new(path);
    check_trusted(path)?;
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_ICON_SIZE {
        return Err(format!("{size} bytes, at most {MAX_ICON_SIZE}"));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if !icon_bytes_valid(mime, &bytes) {
        return Err(format!("not a valid {mime} file"));
    }
    Ok(data_url(mime, &bytes))
}

/// The administrator's icon as a data URL, read once per run. A missing,
/// untrusted or invalid file is logged and gives `None` (the Plumed logo
/// stays): only a bad path makes the policy unparsable.
pub fn admin_icon() -> Option<&'static str> {
    static ICON: OnceLock<Option<String>> = OnceLock::new();
    ICON.get_or_init(|| {
        let path = current().icon.as_deref()?;
        match read_icon(path) {
            Ok(url) => Some(url),
            Err(e) => {
                report(
                    Level::Warn,
                    format!("Administrator policy: icon {path} ignored: {e}"),
                );
                None
            }
        }
    })
    .as_deref()
}

/// An update mirror as a base URL without a trailing slash: https (http
/// only on localhost, like a relay), a path prefix allowed, no query or
/// fragment since routes are appended to it.
fn mirror_base(mirror: &str) -> Result<String, String> {
    let error = |e: String| format!("update_mirror: {e}");
    crate::remote_mic::client::origin_of(mirror).map_err(error)?;
    if mirror.contains(['?', '#']) {
        return Err(error("no query or fragment allowed".to_owned()));
    }
    Ok(mirror.trim().trim_end_matches('/').to_owned())
}

/// What became of `policy.json` at launch, shown in Settings > General so
/// users know whether their institution manages Plumed.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PolicyStatus {
    /// No file (or no machine folder on this system): nothing locked.
    None,
    /// The administrator's file was read and applied.
    Applied,
    /// The administrator's file could not be read or parsed: the strictest
    /// policy applies.
    Unreadable,
    /// A file a regular user could have written was ignored.
    Untrusted,
}

impl PolicyStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Applied => "applied",
            Self::Unreadable => "unreadable",
            Self::Untrusted => "untrusted",
        }
    }
}

/// The outcome of reading `policy.json`: the policy to apply, its status
/// and the problems to report.
#[derive(Debug, PartialEq, Eq)]
struct Loaded {
    policy: Policy,
    status: PolicyStatus,
    problems: Vec<(Level, String)>,
}

/// The policy to apply for the outcome of reading `policy.json`. A file a
/// user could have written is ignored (it is not the administrator's); the
/// administrator's own file that does not parse forbids every feature it
/// could forbid.
fn from_read(read: Result<Option<String>, AdminFileError>) -> Loaded {
    let unreadable = |e: String| Loaded {
        policy: Policy::strictest(),
        status: PolicyStatus::Unreadable,
        problems: vec![(
            Level::Error,
            format!("Administrator policy unreadable, every lockable feature is off: {e}"),
        )],
    };
    match read {
        Ok(None) => Loaded {
            policy: Policy::default(),
            status: PolicyStatus::None,
            problems: Vec::new(),
        },
        Ok(Some(content)) => match parse(&content) {
            Ok((policy, warnings)) => Loaded {
                policy,
                status: PolicyStatus::Applied,
                problems: warnings.into_iter().map(|w| (Level::Warn, w)).collect(),
            },
            Err(e) => unreadable(e),
        },
        // A file only an administrator could have written but that cannot be
        // read fails closed; one anybody could have written is ignored.
        Err(AdminFileError::Unreadable(e)) => unreadable(e),
        Err(AdminFileError::Untrusted(e)) => Loaded {
            policy: Policy::default(),
            status: PolicyStatus::Untrusted,
            problems: vec![(Level::Warn, format!("Administrator policy ignored: {e}"))],
        },
    }
}

/// The policy of this computer and how it was obtained, read once per run.
fn loaded() -> &'static Loaded {
    static POLICY: OnceLock<Loaded> = OnceLock::new();
    POLICY.get_or_init(|| {
        let loaded = match machine_dir() {
            Some(dir) => from_read(read_trusted(&dir.join(POLICY_FILE))),
            None => from_read(Ok(None)),
        };
        for (level, problem) in &loaded.problems {
            report(*level, problem.clone());
        }
        loaded
    })
}

/// The policy of this computer, read once per run (see `from_read`).
pub fn current() -> &'static Policy {
    &loaded().policy
}

/// What became of `policy.json` at launch.
pub fn status() -> PolicyStatus {
    loaded().status
}

/// What an administrator checks: the policy's status and every problem
/// with their setup reported so far (`admin::report`).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct PolicyReport {
    pub status: PolicyStatus,
    pub warnings: Vec<String>,
}

/// The current [`PolicyReport`]. Reads the policy and the icon first, so
/// their problems are listed even before the interface asked for them.
pub fn policy_report() -> PolicyReport {
    let status = status();
    admin_icon();
    PolicyReport {
        status,
        warnings: problems(),
    }
}

/// GUI launch: writes the enforced settings back to disk and deletes what a
/// forbidden feature left there (the usage statistics files), so a policy
/// added after the user opted in leaves no trace of it.
pub fn apply_at_launch(app: &AppHandle) {
    let policy = current();
    if !policy.allows(Feature::Telemetry) {
        if let Err(e) = crate::telemetry::forget(app) {
            warn!("Administrator policy: statistics files not deleted: {e}");
        }
    }
    if !policy.allow_meeting_backup {
        crate::meeting::backup::delete(app);
    }
    if *policy != Policy::default() {
        // load_settings already enforces the policy, saving persists it.
        if let Err(e) = settings::save_settings(app, &settings::load_settings(app)) {
            warn!("Administrator policy: settings not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The policy alone (the warnings have their own test).
    fn parse(content: &str) -> Result<Policy, String> {
        super::parse(content).map(|(policy, _)| policy)
    }

    #[test]
    fn an_empty_policy_locks_nothing() {
        assert_eq!(parse("{}").unwrap(), Policy::default());
        let mut s = AppSettings {
            telemetry_enabled: true,
            remote_mic_enabled: true,
            ..AppSettings::default()
        };
        assert!(!Policy::default().enforce(&mut s));
        assert!(s.telemetry_enabled && s.remote_mic_enabled);
    }

    /// The template copied from Settings > General is a valid policy that
    /// locks nothing, lists optional keys as `null` and no removed key.
    #[test]
    fn the_template_parses_back_to_no_policy() {
        let template = policy_template();
        assert_eq!(
            super::parse(&template).unwrap(),
            (Policy::default(), Vec::new())
        );
        let keys =
            serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&template).unwrap();
        assert_eq!(keys["paste_method"], serde_json::Value::Null);
        assert_eq!(keys["telemetry"], "daily");
        assert!(!keys.contains_key("hide_author_mention"));
        assert!(!keys.contains_key("allow_telemetry"));
        assert_eq!(keys.len(), super::policy_keys::KEYS.len());
    }

    /// Personal mode (no policy file): every setting the policy can touch is
    /// left exactly as the user chose it, and no setter is refused.
    #[test]
    fn without_a_policy_every_setting_and_setter_is_left_alone() {
        let p = Policy::default();
        let mut s = AppSettings {
            telemetry_enabled: true,
            remote_mic_enabled: true,
            local_api_enabled: true,
            medical_data_update_check: true,
            block_cli_import: false,
            speechmike_enabled: true,
            decoding_details: true,
            app_update_channel: UpdateChannel::Beta,
            remote_mic_url: "https://my-relay.example.org".to_owned(),
            ..AppSettings::default()
        };
        let before = serde_json::to_value(&s).unwrap();
        assert!(!p.enforce(&mut s));
        assert_eq!(serde_json::to_value(&s).unwrap(), before);
        for feature in [
            Feature::Telemetry,
            Feature::PhoneMic,
            Feature::LocalApi,
            Feature::MedicalDataUpdates,
            Feature::CliImport,
            Feature::CommandLine,
            Feature::SpeechMike,
            Feature::DebugLogs,
            Feature::SavedHistory,
            Feature::KeptRecordings,
            Feature::MeetingBackup,
            Feature::ClipboardCopy,
            Feature::DecodingDetails,
        ] {
            assert!(p.allows(feature));
            assert_eq!(p.check_turn_on(feature, true), Ok(()));
        }
        for channel in [
            UpdateChannel::Stable,
            UpdateChannel::Beta,
            UpdateChannel::Disabled,
        ] {
            assert_eq!(p.check_channel(channel), Ok(()));
        }
        assert_eq!(p.check_relay("https://any.example.org"), Ok(()));
        assert_eq!(p.check_rules_install(), Ok(()));
        assert_eq!(
            p.check_paste_method(&PasteMethod::CtrlShiftV, false),
            Ok(())
        );
        assert!(!p.health_endpoint);
        for page in [Page::Tutorial, Page::Meeting, Page::Corrections] {
            assert!(!p.hides(page));
        }
    }

    #[test]
    fn the_status_tells_each_outcome_of_reading_the_file() {
        let outcome = |read| {
            let loaded = from_read(read);
            (loaded.policy, loaded.status, loaded.problems.len())
        };
        assert_eq!(
            outcome(Ok(None)),
            (Policy::default(), PolicyStatus::None, 0)
        );
        let loaded = from_read(Ok(Some(r#"{"allow_phone_mic": false}"#.to_owned())));
        assert_eq!(loaded.status, PolicyStatus::Applied);
        assert!(!loaded.policy.allow_phone_mic && loaded.problems.is_empty());
        let unparsable = from_read(Ok(Some("{not json".to_owned())));
        assert_eq!(unparsable.policy, Policy::strictest());
        assert_eq!(unparsable.status, PolicyStatus::Unreadable);
        assert_eq!(unparsable.problems[0].0, Level::Error);
        assert!(unparsable.problems[0].1.contains("unreadable"));
        assert_eq!(
            outcome(Err(AdminFileError::Unreadable("too big".to_owned()))),
            (Policy::strictest(), PolicyStatus::Unreadable, 1)
        );
        let untrusted = from_read(Err(AdminFileError::Untrusted("user folder".to_owned())));
        assert_eq!(untrusted.policy, Policy::default());
        assert_eq!(untrusted.status, PolicyStatus::Untrusted);
        assert_eq!(
            untrusted.problems,
            vec![(
                Level::Warn,
                "Administrator policy ignored: user folder".to_owned()
            )]
        );
    }

    #[test]
    fn the_removed_author_mention_key_is_ignored_with_a_warning() {
        let (policy, warnings) =
            super::parse(r#"{"hide_author_mention": true, "allow_phone_mic": false}"#).unwrap();
        assert_eq!(
            policy,
            Policy {
                allow_phone_mic: false,
                ..Policy::default()
            }
        );
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("hide_author_mention ignored"));
        let loaded = from_read(Ok(Some(r#"{"hide_author_mention": false}"#.to_owned())));
        assert_eq!(loaded.status, PolicyStatus::Applied);
        assert_eq!(loaded.problems[0].0, Level::Warn);
        // Never sent to the interface.
        let json = serde_json::to_value(&policy).unwrap();
        assert!(json.get("hide_author_mention").is_none());
        assert_eq!(super::parse("{}").unwrap().1, Vec::<String>::new());
    }

    #[test]
    fn the_telemetry_frequency_spaces_the_sends_or_forbids_them() {
        assert_eq!(parse("{}").unwrap().telemetry, TelemetryFrequency::Daily);
        let weekly = parse(r#"{"telemetry": "weekly"}"#).unwrap();
        assert_eq!(weekly.telemetry.days_between_sends(), Some(7));
        assert!(weekly.allows(Feature::Telemetry));
        let never = parse(
            r#"{"telemetry": "no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics"}"#,
        )
        .unwrap();
        assert_eq!(never.telemetry.days_between_sends(), None);
        assert!(!never.allows(Feature::Telemetry));
        assert!(parse(r#"{"telemetry": "never"}"#).is_err());
        assert!(parse(r#"{"telemetry": false}"#).is_err());
        assert_eq!(Policy::strictest().telemetry, TelemetryFrequency::Never);
    }

    #[test]
    fn paths_and_lists_are_strictly_checked() {
        let err = parse(r#"{"model_folder": ""}"#).unwrap_err();
        assert_eq!(err, "model_folder: must be an absolute path");
        let err = parse(r#"{"rules_folder": "/srv/r\u202egles"}"#).unwrap_err();
        assert_eq!(
            err,
            "rules_folder: control or bidi characters are not allowed"
        );
        let err = parse(r#"{"icon": "logo.png"}"#).unwrap_err();
        assert_eq!(err, "icon: must be an absolute path");
        let err = parse(r#"{"hidden_pages": ["meeting", "meeting"]}"#).unwrap_err();
        assert_eq!(err, "hidden_pages: Meeting listed twice");
        assert!(parse(r#"{"hidden_settings_tabs": ["logs", "audio", "logs"]}"#).is_err());
        assert!(parse(r#"{"hidden_pages": "meeting"}"#).is_err());
        assert!(parse(r#"{"health_endpoint": 1}"#).is_err());
        assert!(parse(r#"{"model_folder": ["/srv/model"]}"#).is_err());
    }

    #[test]
    fn keys_another_key_makes_useless_are_warned_about() {
        let warnings = |content| super::parse(content).unwrap().1;
        assert_eq!(
            warnings(r#"{"allow_non_plumed_models": true}"#),
            ["Administrator policy: allow_non_plumed_models ignored (no model_folder)"]
        );
        assert_eq!(
            warnings(r#"{"health_endpoint": true, "allow_local_api": false}"#),
            ["Administrator policy: health_endpoint ignored (allow_local_api is false)"]
        );
        assert_eq!(
            warnings(r#"{"phone_mic_relay": "https://r.example.org", "allow_phone_mic": false}"#),
            ["Administrator policy: phone_mic_relay ignored (allow_phone_mic is false)"]
        );
        assert!(warnings(r#"{"health_endpoint": true, "allow_phone_mic": false}"#).is_empty());
    }

    #[test]
    fn typos_and_unknown_values_are_refused() {
        assert!(parse(r#"{"allow_telemetrie": false}"#).is_err());
        assert!(parse(r#"{"app_update_channel": "nightly"}"#).is_err());
        assert!(parse(r#"{"hidden_pages": ["home"]}"#).is_err());
        assert!(parse(r#"{"hidden_settings_tabs": ["general"]}"#).is_err());
        // The About tab (author, credits, licenses) can never be hidden.
        assert!(parse(r#"{"hidden_settings_tabs": ["about"]}"#).is_err());
        assert!(parse(r#"{"allow_phone_mic": "no"}"#).is_err());
    }

    #[test]
    fn parses_every_key() {
        let p = parse(
            r#"{"app_update_channel": "disabled",
                "telemetry": "no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics",
                "allow_phone_mic": false, "allow_local_api": true,
                "allow_medical_data_updates": false, "allow_cli_import": false,
                "hidden_pages": ["meeting", "tutorial"],
                "hidden_settings_tabs": ["import-export", "faq", "logs"],
                "health_endpoint": true, "allow_speechmike": false,
                "phone_mic_relay": "https://relay.example.org/",
                "update_mirror": "https://mirror.example.org/plumed/"}"#,
        )
        .unwrap();
        assert_eq!(p.app_update_channel, Some(UpdateChannel::Disabled));
        assert!(!p.allows(Feature::PhoneMic) && p.allows(Feature::LocalApi));
        assert!(p.hides(Page::Meeting) && !p.hides(Page::Corrections));
        assert!(p.health_endpoint);
        assert!(!p.allow_speechmike);
        assert_eq!(
            p.phone_mic_relay.as_deref(),
            Some("https://relay.example.org")
        );
        assert_eq!(
            p.update_mirror.as_deref(),
            Some("https://mirror.example.org/plumed")
        );
        assert_eq!(
            p.hidden_settings_tabs,
            vec![
                SettingsTab::ImportExport,
                SettingsTab::Faq,
                SettingsTab::Logs
            ]
        );
    }

    #[test]
    fn enforce_turns_off_and_answers_the_locked_questions() {
        let p = parse(
            r#"{"app_update_channel": "disabled",
                "telemetry": "no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics",
                "allow_phone_mic": false, "allow_local_api": false,
                "allow_medical_data_updates": false, "allow_cli_import": false,
                "allow_speechmike": false}"#,
        )
        .unwrap();
        let mut s = AppSettings {
            telemetry_enabled: true,
            remote_mic_enabled: true,
            local_api_enabled: true,
            medical_data_update_check: true,
            block_cli_import: false,
            speechmike_enabled: true,
            ..AppSettings::default()
        };
        assert!(p.enforce(&mut s));
        assert!(!s.telemetry_enabled && s.telemetry_asked);
        assert!(!s.remote_mic_enabled && !s.local_api_enabled);
        assert!(!s.medical_data_update_check && s.medical_data_update_asked);
        assert!(s.block_cli_import);
        assert!(!s.speechmike_enabled);
        assert_eq!(s.app_update_channel, UpdateChannel::Disabled);
        assert!(s.app_update_channel_asked);
        assert!(!p.enforce(&mut s), "enforcing twice changes nothing");
    }

    #[test]
    fn privacy_locks_turn_off_what_keeps_text_on_the_machine() {
        let p = parse(
            r#"{"allow_debug_logs": false, "allow_saved_history": false,
                "allow_kept_recordings": false, "allow_meeting_backup": false,
                "allow_clipboard_copy": false, "allow_decoding_details": false,
                "paste_method": "direct"}"#,
        )
        .unwrap();
        let mut s = AppSettings {
            log_level: "TRACE".to_owned(),
            persist_history: true,
            keep_recordings: true,
            meeting_backup_audio: true,
            meeting_backup_text: true,
            meeting_backup_metadata: true,
            meeting_backup_persistent: true,
            copy_to_clipboard: true,
            decoding_details: true,
            paste_method: PasteMethod::CtrlShiftV,
            auto_insert: false,
            ..AppSettings::default()
        };
        assert!(p.enforce(&mut s));
        assert_eq!(s.log_level, "info");
        assert!(!s.persist_history && !s.keep_recordings);
        assert!(!s.meeting_backup_audio && !s.meeting_backup_text);
        assert!(!s.meeting_backup_metadata && !s.meeting_backup_persistent);
        assert!(!s.copy_to_clipboard && !s.decoding_details);
        assert_eq!(s.paste_method, PasteMethod::Direct);
        assert!(!p.enforce(&mut s), "enforcing twice changes nothing");
        for f in [
            Feature::DebugLogs,
            Feature::SavedHistory,
            Feature::KeptRecordings,
            Feature::MeetingBackup,
            Feature::ClipboardCopy,
            Feature::DecodingDetails,
        ] {
            assert_eq!(p.check_turn_on(f, true), Err(LOCKED.into()));
            assert_eq!(p.check_turn_on(f, false), Ok(()));
        }
        assert!(s.auto_insert);
        assert_eq!(p.check_paste_method(&PasteMethod::Direct, true), Ok(()));
        for (method, auto_insert) in [(PasteMethod::CtrlV, true), (PasteMethod::Direct, false)] {
            assert_eq!(
                p.check_paste_method(&method, auto_insert),
                Err(LOCKED.into())
            );
        }
    }

    #[test]
    fn a_quiet_log_level_survives_the_debug_lock() {
        let p = parse(r#"{"allow_debug_logs": false}"#).unwrap();
        let mut s = AppSettings {
            log_level: "warn".to_owned(),
            ..AppSettings::default()
        };
        assert!(!p.enforce(&mut s));
        assert_eq!(s.log_level, "warn");
        use log::LevelFilter;
        assert_eq!(p.cap_log_level(LevelFilter::Trace), LevelFilter::Info);
        assert_eq!(p.cap_log_level(LevelFilter::Debug), LevelFilter::Info);
        assert_eq!(p.cap_log_level(LevelFilter::Warn), LevelFilter::Warn);
        assert_eq!(
            Policy::default().cap_log_level(LevelFilter::Trace),
            LevelFilter::Trace
        );
    }

    #[test]
    fn verbose_log_levels() {
        for level in ["debug", "trace", "Debug", "TRACE"] {
            assert!(is_verbose_log_level(level), "{level}");
        }
        for level in ["info", "warn", "error", "off", ""] {
            assert!(!is_verbose_log_level(level), "{level}");
        }
    }

    #[test]
    fn an_unknown_paste_method_is_refused() {
        assert!(parse(r#"{"paste_method": "shift_insert"}"#).is_err());
    }

    #[test]
    fn only_turning_a_forbidden_feature_on_is_refused() {
        let p = Policy::strictest();
        assert_eq!(
            p.check_turn_on(Feature::Telemetry, true),
            Err(LOCKED.into())
        );
        assert_eq!(p.check_turn_on(Feature::Telemetry, false), Ok(()));
        assert_eq!(
            Policy::default().check_turn_on(Feature::Telemetry, true),
            Ok(())
        );
    }

    #[test]
    fn a_pinned_channel_refuses_the_others() {
        let p = parse(r#"{"app_update_channel": "stable"}"#).unwrap();
        assert_eq!(p.check_channel(UpdateChannel::Stable), Ok(()));
        assert!(p.check_channel(UpdateChannel::Beta).is_err());
        assert_eq!(Policy::default().check_channel(UpdateChannel::Beta), Ok(()));
    }

    #[test]
    fn an_update_mirror_must_be_https_without_query() {
        assert!(parse(r#"{"update_mirror": "http://mirror.example.org"}"#).is_err());
        assert!(parse(r#"{"update_mirror": "https://mirror.example.org/?a=1"}"#).is_err());
        assert!(parse(r#"{"update_mirror": "mirror.example.org"}"#).is_err());
        let p = parse(r#"{"update_mirror": "http://localhost:8080/"}"#).unwrap();
        assert_eq!(p.update_mirror.as_deref(), Some("http://localhost:8080"));
        assert_eq!(Policy::strictest().update_mirror, None);
    }

    #[test]
    fn a_model_folder_must_be_absolute() {
        let err = parse(r#"{"model_folder": "models/ultimed"}"#).unwrap_err();
        assert_eq!(err, "model_folder: must be an absolute path");
        let dir = std::env::temp_dir().join("plumed-model");
        let json = serde_json::json!({"model_folder": dir, "allow_non_plumed_models": true});
        let p = parse(&json.to_string()).unwrap();
        assert_eq!(p.model_folder.as_deref(), dir.to_str());
        assert!(p.allow_non_plumed_models);
        let none = parse("{}").unwrap();
        assert_eq!(none.model_folder, None);
        assert!(!none.allow_non_plumed_models);
        assert_eq!(Policy::strictest().model_folder, None);
    }

    #[test]
    fn a_rules_folder_must_be_absolute_and_locks_the_rules_updates() {
        let err = parse(r#"{"rules_folder": "regles"}"#).unwrap_err();
        assert_eq!(err, "rules_folder: must be an absolute path");
        let dir = std::env::temp_dir().join("plumed-rules");
        let p = parse(&serde_json::json!({"rules_folder": dir}).to_string()).unwrap();
        assert_eq!(p.rules_folder.as_deref(), dir.to_str());
        assert!(!p.allows(Feature::MedicalDataUpdates));
        assert_eq!(
            p.check_turn_on(Feature::MedicalDataUpdates, true),
            Err(LOCKED.into())
        );
        assert_eq!(p.check_rules_install(), Err(LOCKED.into()));
        assert_eq!(Policy::default().check_rules_install(), Ok(()));
        let mut s = AppSettings {
            medical_data_update_check: true,
            ..AppSettings::default()
        };
        assert!(p.enforce(&mut s));
        assert!(!s.medical_data_update_check && s.medical_data_update_asked);
        assert!(!p.enforce(&mut s));
        assert_eq!(Policy::strictest().rules_folder, None);
    }

    #[test]
    fn an_imposed_relay_must_be_https_and_wins_over_the_settings() {
        assert!(parse(r#"{"phone_mic_relay": "http://relay.example.org"}"#).is_err());
        assert!(parse(r#"{"phone_mic_relay": "not a url"}"#).is_err());
        let p = parse(r#"{"phone_mic_relay": "https://relay.example.org/path"}"#).unwrap();
        let mut s = AppSettings::default();
        assert!(p.enforce(&mut s));
        assert_eq!(s.remote_mic_url, "https://relay.example.org");
        assert!(!p.enforce(&mut s));
        assert!(p.check_relay("https://relay.example.org").is_ok());
        assert!(p.check_relay("https://turn.plumed.fr").is_err());
        assert!(Policy::default()
            .check_relay("https://turn.plumed.fr")
            .is_ok());
    }

    #[test]
    fn a_forbidden_command_line_refuses_commands_but_not_plain_launches() {
        let forbidding = parse(r#"{"allow_command_line": false}"#).unwrap();
        assert!(forbidding
            .check_command(Ok(Some("--transcription")))
            .is_err());
        assert_eq!(forbidding.check_command::<&str>(Ok(None)), Ok(None));
        assert_eq!(
            forbidding.check_command::<&str>(Err("typo".into())),
            Err("typo".into())
        );
        assert!(!forbidding.allows(Feature::CliImport));
        let default = Policy::default();
        assert_eq!(default.check_command(Ok(Some("x"))), Ok(Some("x")));
    }

    #[test]
    fn the_strictest_policy_hides_nothing_and_pins_nothing() {
        let p = Policy::strictest();
        assert!(p.hidden_pages.is_empty() && p.hidden_settings_tabs.is_empty());
        assert_eq!(p.app_update_channel, None);
        assert_eq!(p.paste_method, None);
        assert!(!p.health_endpoint);
        for f in [
            Feature::Telemetry,
            Feature::PhoneMic,
            Feature::LocalApi,
            Feature::MedicalDataUpdates,
            Feature::CliImport,
            Feature::CommandLine,
            Feature::SpeechMike,
            Feature::DebugLogs,
            Feature::SavedHistory,
            Feature::KeptRecordings,
            Feature::MeetingBackup,
            Feature::ClipboardCopy,
            Feature::DecodingDetails,
        ] {
            assert!(!p.allows(f));
        }
    }

    #[test]
    fn branding_keys_parse_and_lock_nothing() {
        let icon = std::env::temp_dir().join("logo.PNG");
        let p = parse(
            &serde_json::json!({
                "institution_name": "  CH de Vauclaire ",
                "icon": icon,
                "primary_color": "#1A2b3C",
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(p.institution_name.as_deref(), Some("CH de Vauclaire"));
        assert_eq!(p.icon.as_deref(), icon.to_str());
        assert_eq!(p.primary_color.as_deref(), Some("#1A2b3C"));
        assert!(p.allows(Feature::Telemetry) && p.allows(Feature::PhoneMic));
        let empty = parse("{}").unwrap();
        assert_eq!(empty.institution_name, None);
        assert_eq!(empty.icon, None);
        assert_eq!(empty.primary_color, None);
        let strictest = Policy::strictest();
        assert!(strictest.institution_name.is_none() && strictest.icon.is_none());
        assert!(strictest.primary_color.is_none());
    }

    #[test]
    fn bad_branding_values_make_the_policy_unparsable() {
        let icon =
            |name: &str| serde_json::json!({ "icon": std::env::temp_dir().join(name) }).to_string();
        assert_eq!(
            parse(r#"{"icon": "logo.png"}"#).unwrap_err(),
            "icon: must be an absolute path"
        );
        assert!(parse(&icon("logo.gif")).unwrap_err().starts_with("icon:"));
        assert!(parse(&icon("logo")).unwrap_err().starts_with("icon:"));
        for color in ["1a2b3c", "#1a2b3", "#1a2b3c4", "#1a2b3g", "red", "#１a2b3c"] {
            let json = serde_json::json!({ "primary_color": color }).to_string();
            assert_eq!(
                parse(&json).unwrap_err(),
                "primary_color: must be #rrggbb",
                "{color}"
            );
        }
        for name in [
            "",
            "   ",
            &"a".repeat(81),
            "CH\u{7}",
            "CH\u{202e}lit",
            "TODO : nom",
        ] {
            let json = serde_json::json!({ "institution_name": name }).to_string();
            assert!(
                parse(&json).unwrap_err().starts_with("institution_name:"),
                "{name:?}"
            );
        }
        let longest = serde_json::json!({ "institution_name": "é".repeat(80) }).to_string();
        assert!(parse(&longest).is_ok());
    }

    #[test]
    fn icon_types_come_from_the_extension() {
        assert_eq!(icon_mime("/a/logo.png"), Some("image/png"));
        assert_eq!(icon_mime("/a/logo.JPG"), Some("image/jpeg"));
        assert_eq!(icon_mime("/a/logo.jpeg"), Some("image/jpeg"));
        assert_eq!(icon_mime("/a/logo.webp"), Some("image/webp"));
        assert_eq!(icon_mime("/a/logo.svg"), Some("image/svg+xml"));
        assert_eq!(icon_mime("/a/logo.svgz"), None);
        assert_eq!(icon_mime("/a/png"), None);
    }

    #[test]
    fn icon_bytes_must_match_their_type() {
        assert!(icon_bytes_valid("image/png", b"\x89PNG\r\n\x1a\nrest"));
        assert!(!icon_bytes_valid("image/png", b"\xff\xd8\xff"));
        assert!(icon_bytes_valid("image/jpeg", b"\xff\xd8\xff\xe0"));
        assert!(!icon_bytes_valid("image/jpeg", b"\xff\xd8"));
        assert!(icon_bytes_valid("image/webp", b"RIFF\x10\0\0\0WEBPVP8 "));
        assert!(!icon_bytes_valid("image/webp", b"RIFF\x10\0\0\0WAVE"));
        assert!(!icon_bytes_valid("image/webp", b"RIFF"));
        assert!(icon_bytes_valid("image/svg+xml", b"<svg xmlns='x'/>"));
        assert!(icon_bytes_valid(
            "image/svg+xml",
            b"\xef\xbb\xbf \n\t<?xml version='1.0'?><svg/>"
        ));
        assert!(!icon_bytes_valid("image/svg+xml", b"<html><svg/></html>"));
        assert!(!icon_bytes_valid("image/gif", b"GIF89a"));
    }

    #[test]
    fn icons_become_data_urls() {
        assert_eq!(
            data_url("image/png", b"\x89PNG"),
            "data:image/png;base64,iVBORw=="
        );
        assert_eq!(
            data_url("image/svg+xml", b"<svg/>"),
            "data:image/svg+xml;base64,PHN2Zy8+"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_user_owned_icon_is_refused() {
        // SAFETY: geteuid has no preconditions and cannot fail.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = std::env::temp_dir().join(format!("plumed-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(read_icon(path.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
