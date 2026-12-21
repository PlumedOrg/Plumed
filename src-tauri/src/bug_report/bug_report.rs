//! Debug information for bug reports (Plumed fork, written with Claude Code):
//! the version, system, main settings and which servers this computer can
//! reach, as TOML the user copies into a GitHub issue or an email. Nothing
//! is sent: the dialog only shows it. Never any text, path, rule or word:
//! the same allowlist as the usage statistics (`telemetry::environment`,
//! `telemetry::feature_flags`), plus a few settings that explain most bugs.

use super::probes::{test_connections, Connection};
use super::toml::Toml;
use crate::medical::data_update::{self, DataStatus};
use crate::settings::AppSettings;
use crate::telemetry::{Environment, FeatureFlags};
use serde::Serialize;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
pub struct BugReport {
    pub toml: String,
    pub connections: Vec<Connection>,
}

/// What `toml` reads besides the settings, gathered by `report`.
struct Facts {
    env: Environment,
    flags: FeatureFlags,
    /// `None` when the medical data status could not be read.
    data: Option<DataStatus>,
    linux: Option<LinuxFacts>,
    connections: Vec<Connection>,
    /// Windows proxy settings (`utils::winhttp::diagnostics`), `None` on
    /// other systems.
    windows_proxy: Option<Vec<(String, String)>>,
}

struct LinuxFacts {
    distro: Option<String>,
    session: Option<String>,
    desktop: Option<String>,
}

#[cfg(target_os = "linux")]
fn linux_facts() -> Option<LinuxFacts> {
    use crate::utils::platform::{get_linux_distro_info, get_linux_session_type};
    let info = get_linux_distro_info();
    Some(LinuxFacts {
        distro: info.as_ref().and_then(|i| i.os_name.clone()),
        session: get_linux_session_type().map(|s| s.as_str().to_owned()),
        desktop: info.map(|i| i.desktop_env.as_str().to_owned()),
    })
}

#[cfg(not(target_os = "linux"))]
fn linux_facts() -> Option<LinuxFacts> {
    None
}

/// The proxy settings of Windows, redacted (counts and kinds, never a host),
/// and what the automatic configuration picks for GitHub. Reads the system
/// settings and may run the PAC file or WPAD lookup Windows is set to use.
#[cfg(windows)]
async fn windows_proxy() -> Option<Vec<(String, String)>> {
    use plumed_relay_protocol::releases::{ReleaseFile, GITHUB_URL};
    let url = format!("{GITHUB_URL}{}", ReleaseFile::LatestJson.github_path());
    let lines = tokio::task::spawn_blocking(move || crate::utils::winhttp::diagnostics(&url))
        .await
        .unwrap_or_else(|e| vec![("error".to_owned(), e.to_string())]);
    Some(lines)
}

#[cfg(not(windows))]
async fn windows_proxy() -> Option<Vec<(String, String)>> {
    None
}

/// "2026.12.01.1 (downloaded)" or "2026.11.30.1 (bundled)".
fn data_version(bundled: &str, downloaded: Option<&str>) -> String {
    match downloaded {
        Some(version) => format!("{version} (downloaded, bundled {bundled})"),
        None => format!("{bundled} (bundled)"),
    }
}

fn toml(settings: &AppSettings, facts: &Facts) -> String {
    let Facts {
        env,
        flags,
        data,
        linux,
        connections,
        windows_proxy,
    } = facts;
    let mut t = Toml::default();
    t.comment("Plumed debug information (no dictation, audio or personal data)");

    t.table("app");
    t.string("version", &env.version);
    t.string("update_channel", env.update_channel);
    t.string(
        "install_kind",
        env.install_kind.as_deref().unwrap_or("unknown"),
    );
    t.string("language", &env.language);
    t.string("model", env.model);
    t.string("institution_mode", env.institution_mode);
    t.bool("admin_preset", env.admin_preset);
    if let Some(data) = data {
        t.string(
            "medical_data",
            &data_version(data.bundled_version, data.downloaded_version.as_deref()),
        );
        t.string(
            "dictation_rules",
            &data_version(
                data.dictation_bundled_version,
                data.dictation_downloaded_version.as_deref(),
            ),
        );
    }

    t.table("system");
    t.string("os", env.os);
    t.string("arch", env.arch);
    if let Some(linux) = linux {
        let unknown = |v: &Option<String>| v.clone().unwrap_or_else(|| "unknown".to_owned());
        t.string("distribution", &unknown(&linux.distro));
        t.string("session", &unknown(&linux.session));
        t.string("desktop", &unknown(&linux.desktop));
    }

    t.table("settings");
    t.string("record_mode", flags.record_mode);
    t.string("paste_method", &format!("{:?}", settings.paste_method));
    t.bool("copy_to_clipboard", settings.copy_to_clipboard);
    t.int(
        "audio_speed_percent",
        u64::from(settings.audio_speed_percent),
    );
    t.bool("shorten_pauses", settings.shorten_pauses);
    t.bool("speechmike_enabled", settings.speechmike_enabled);
    t.bool("decoding_details", settings.decoding_details);
    t.bool("persist_history", settings.persist_history);
    t.bool("keep_recordings", settings.keep_recordings);
    t.string("log_level", &settings.log_level);
    t.bool("phrase_boosting", flags.phrase_boosting);
    t.bool("confusion_rescoring", flags.confusion_rescoring);
    t.bool("grammar", flags.grammar);
    t.string("user_rules", flags.user_rules);
    t.bool("medical_rules_edited", flags.medical_rules_edited);
    t.string("dictionary_words", flags.dictionary_words);
    t.string("text_templates", flags.text_templates);
    t.bool("phone_mic", flags.remote_mic);
    t.bool(
        "phone_mic_custom_relay",
        settings.remote_mic_url != crate::remote_mic::client::DEFAULT_RELAY,
    );
    t.bool("local_api", flags.local_api);

    t.table("connections");
    t.bool(
        "server_address_fallback_used",
        crate::utils::http::server_address_in_use(),
    );
    for connection in connections {
        t.string(&connection.host, &connection.describe());
    }

    if let Some(lines) = windows_proxy {
        t.table("windows_proxy");
        t.bool(
            "winhttp_fallback_used",
            crate::utils::http::winhttp_in_use(),
        );
        for (key, value) in lines {
            t.string(key, value);
        }
    }
    t.finish()
}

/// Gathers everything, testing the connections (up to about 10 s).
pub async fn report(app: &AppHandle) -> BugReport {
    let settings = crate::settings::load_settings(app);
    let (data, connections, windows_proxy) = tokio::join!(
        data_update::status(app),
        test_connections(),
        windows_proxy()
    );
    let facts = Facts {
        env: crate::telemetry::environment(app, &settings),
        flags: crate::telemetry::feature_flags(app, &settings),
        data: data.ok(),
        linux: linux_facts(),
        connections,
        windows_proxy,
    };
    BugReport {
        toml: toml(&settings, &facts),
        connections: facts.connections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_version_says_which_set_is_used() {
        assert_eq!(data_version("1", None), "1 (bundled)");
        assert_eq!(data_version("1", Some("2")), "2 (downloaded, bundled 1)");
    }

    #[test]
    fn report_lists_every_section_and_connection() {
        let facts = Facts {
            env: Environment {
                version: "1.9.0".into(),
                update_channel: "stable",
                os: "linux",
                arch: "x86_64",
                install_kind: Some("deb".into()),
                language: "fr".into(),
                model: "ultra-v1-int8",
                institution_mode: "applied",
                admin_preset: true,
                telemetry_frequency: "daily",
            },
            flags: FeatureFlags {
                user_rules: "0",
                medical_rules_edited: false,
                dictionary_words: "0",
                text_templates: "0",
                record_mode: "push_to_talk",
                remote_mic: false,
                confusion_rescoring: true,
                phrase_boosting: true,
                grammar: true,
                dci_capitals: true,
                brand_dci: true,
                tutorial_completed: false,
                local_api: false,
            },
            data: None,
            linux: None,
            connections: vec![Connection {
                host: "models.plumed.fr".into(),
                ok: false,
                millis: 80,
                error: Some("HTTP 403".into()),
                via_winhttp: false,
            }],
            windows_proxy: Some(vec![("system_pac_url".into(), "http".into())]),
        };
        let toml = toml(&AppSettings::default(), &facts);
        for line in [
            "[app]",
            "version = \"1.9.0\"",
            "[system]",
            "os = \"linux\"",
            "[settings]",
            "phone_mic_custom_relay = false",
            "[connections]",
            "\"models.plumed.fr\" = \"probably blocked: HTTP 403 (80 ms)\"",
            "[windows_proxy]",
            "winhttp_fallback_used = false",
            "system_pac_url = \"http\"",
        ] {
            assert!(
                toml.lines().any(|l| l == line),
                "{line} missing from\n{toml}"
            );
        }
        // Its value is global state another test may change.
        assert!(
            toml.lines()
                .any(|l| l.starts_with("server_address_fallback_used = ")),
            "{toml}"
        );
    }
}
