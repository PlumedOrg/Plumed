//! Plumed fork: the versions of `policy.json`'s keys, so a file written for
//! an older Plumed keeps meaning the same thing on every newer one. Rules
//! (docs/ARCHITECTURE.md "Administrator policy"): a key is never renamed,
//! removed or given another meaning; it is retired here with a migration.
//! The tests tie this registry to the policy template, to one frozen file
//! per version (`tests/fixtures/policy/<version>.json`) and to the website's
//! key table, so forgetting a step fails `cargo test`.

use super::policy::TelemetryFrequency;
use serde_json::{Map, Value};

/// Every key `policy.json` accepts, in the template's order, with the first
/// Plumed version accepting it (the "Depuis" column of the website's
/// `deploiement.md`). A new key gets the version that will ship it.
pub const KEYS: &[(&str, &str)] = &[
    ("app_update_channel", "1.14.0"),
    ("telemetry", "1.15.0"),
    ("allow_phone_mic", "1.14.0"),
    ("allow_local_api", "1.14.0"),
    ("allow_medical_data_updates", "1.14.0"),
    ("allow_cli_import", "1.14.0"),
    ("allow_command_line", "1.16.0"),
    ("allow_speechmike", "1.14.0"),
    ("allow_debug_logs", "1.15.0"),
    ("allow_saved_history", "1.15.0"),
    ("allow_kept_recordings", "1.15.0"),
    ("allow_meeting_backup", "1.15.0"),
    ("allow_clipboard_copy", "1.15.0"),
    ("allow_decoding_details", "1.18.0"),
    ("paste_method", "1.15.0"),
    ("hidden_pages", "1.14.0"),
    ("hidden_settings_tabs", "1.14.0"),
    ("health_endpoint", "1.14.0"),
    ("phone_mic_relay", "1.14.0"),
    ("update_mirror", "1.14.0"),
    ("model_folder", "1.14.0"),
    ("allow_non_plumed_models", "1.14.0"),
    ("rules_folder", "1.14.0"),
    ("institution_name", "1.14.0"),
    ("icon", "1.14.0"),
    ("primary_color", "1.14.0"),
];

/// Every value of the keys taking a fixed list of words, with the first
/// Plumed version accepting it: a value of a newer Plumed makes the file
/// unusable on an older one, exactly like a key. A value is never renamed
/// or removed (rename with `#[serde(alias)]`, keep the old word).
#[cfg(test)]
pub const VALUES: &[(&str, &str, &str)] = &[
    ("app_update_channel", "stable", "1.14.0"),
    ("app_update_channel", "beta", "1.14.0"),
    ("app_update_channel", "disabled", "1.14.0"),
    ("telemetry", "daily", "1.15.0"),
    ("telemetry", "weekly", "1.15.0"),
    (
        "telemetry",
        "no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics",
        "1.15.0",
    ),
    ("paste_method", "ctrl_v", "1.15.0"),
    ("paste_method", "ctrl_shift_v", "1.15.0"),
    ("paste_method", "direct", "1.15.0"),
    // Upstream's older spellings, accepted as aliases (undocumented).
    ("paste_method", "CtrlV", "1.15.0"),
    ("paste_method", "CtrlShiftV", "1.15.0"),
    ("paste_method", "Direct", "1.15.0"),
    ("hidden_pages", "tutorial", "1.14.0"),
    ("hidden_pages", "meeting", "1.14.0"),
    ("hidden_pages", "corrections", "1.14.0"),
    ("hidden_settings_tabs", "shortcuts", "1.14.0"),
    ("hidden_settings_tabs", "audio", "1.14.0"),
    ("hidden_settings_tabs", "online", "1.14.0"),
    ("hidden_settings_tabs", "model", "1.14.0"),
    ("hidden_settings_tabs", "overlay", "1.14.0"),
    ("hidden_settings_tabs", "import-export", "1.14.0"),
    ("hidden_settings_tabs", "advanced", "1.14.0"),
    ("hidden_settings_tabs", "logs", "1.14.0"),
    ("hidden_settings_tabs", "faq", "1.16.0"),
];

/// A key a released Plumed accepted and a newer one replaced or dropped. Its
/// files keep working: the key is still accepted and turned into its current
/// form, with a warning telling the administrator what to write instead.
/// Never delete an entry, released files may still carry the key.
#[cfg_attr(not(test), allow(dead_code))] // versions: read by the tests
pub struct Retired {
    pub key: &'static str,
    /// First Plumed version accepting the key.
    pub since: &'static str,
    /// First Plumed version without it.
    pub retired_in: &'static str,
    /// Applies the old value to the file's other keys and returns the
    /// warning, or an error when the file contradicts itself.
    pub migrate: fn(Value, &mut Map<String, Value>) -> Result<String, String>,
}

pub const RETIRED: &[Retired] = &[
    Retired {
        key: "hide_author_mention",
        since: "1.14.0",
        retired_in: "1.15.0",
        migrate: |_, _| {
            Ok("Administrator policy: hide_author_mention ignored (removed: the author mention always stays)".to_owned())
        },
    },
    Retired {
        key: "allow_telemetry",
        since: "1.14.0",
        retired_in: "1.15.0",
        migrate: allow_telemetry,
    },
];

/// `allow_telemetry: false` became the refusing value of `telemetry`;
/// `true` (the default) says nothing. As in 1.15.0, an explicit `"daily"`
/// (the default) does not contradict the refusal.
fn allow_telemetry(value: Value, keys: &mut Map<String, Value>) -> Result<String, String> {
    let refusal = serde_json::to_value(TelemetryFrequency::Never).expect("an enum serializes");
    let daily = serde_json::to_value(TelemetryFrequency::Daily).expect("an enum serializes");
    match value {
        Value::Bool(true) | Value::Null => Ok(
            "Administrator policy: allow_telemetry ignored (deprecated, see telemetry)".to_owned(),
        ),
        Value::Bool(false) => {
            match keys.get("telemetry") {
                None => {}
                Some(frequency) if *frequency == refusal || *frequency == daily => {}
                Some(_) => {
                    return Err("allow_telemetry: deprecated, contradicts telemetry".to_owned())
                }
            }
            keys.insert("telemetry".to_owned(), refusal.clone());
            Ok(format!(
                "Administrator policy: allow_telemetry is deprecated, write \"telemetry\": {refusal} instead"
            ))
        }
        _ => Err("allow_telemetry: must be true or false".to_owned()),
    }
}

/// Turns the retired keys of a file into their current form, returning one
/// warning per retired key found.
pub fn migrate(keys: &mut Map<String, Value>) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    for retired in RETIRED {
        if let Some(value) = keys.remove(retired.key) {
            warnings.push((retired.migrate)(value, keys)?);
        }
    }
    Ok(warnings)
}

/// Refuses keys this Plumed does not know, naming all of them: most likely
/// a typo, or a key of a newer Plumed than the one installed.
pub fn check_known(keys: &Map<String, Value>) -> Result<(), String> {
    let unknown: Vec<String> = keys
        .keys()
        .filter(|key| !KEYS.iter().any(|(known, _)| known == key))
        .map(|key| format!("{key:?}"))
        .collect();
    match unknown.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "unknown key {}: {}",
            unknown.join(", "),
            newer_or_typo()
        )),
    }
}

/// End of the errors a file written for a newer Plumed gets.
pub fn newer_or_typo() -> String {
    format!(
        "Plumed {} does not know it (a typo, or written for a newer Plumed: see the \"Depuis\" column of the documentation)",
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::super::policy::{parse, policy_template};
    use super::*;
    use semver::Version;
    use std::path::{Path, PathBuf};

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
    }

    fn manifest_dir() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    /// The keys a Plumed of this version accepted, in no particular order.
    fn keys_of(release: &Version) -> Vec<&'static str> {
        let current = KEYS
            .iter()
            .filter(|(_, since)| version(since) <= *release)
            .map(|(key, _)| *key);
        let retired = RETIRED
            .iter()
            .filter(|r| version(r.since) <= *release && *release < version(r.retired_in))
            .map(|r| r.key);
        let mut keys: Vec<&str> = current.chain(retired).collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn the_registry_lists_the_template_keys_in_order() {
        let template = policy_template();
        let template_keys: Vec<&str> = template
            .lines()
            .filter_map(|line| line.strip_prefix("  \"")?.split('"').next())
            .collect();
        let registry: Vec<&str> = KEYS.iter().map(|(key, _)| *key).collect();
        assert_eq!(template_keys, registry);
        for retired in RETIRED {
            assert!(
                !registry.contains(&retired.key),
                "{} is retired",
                retired.key
            );
            assert!(version(retired.since) < version(retired.retired_in));
        }
    }

    /// The words a key of [`VALUES`] accepts today, read from serde's
    /// "unknown variant `x`, expected one of `a`, `b`" error.
    fn accepted_words(key: &str) -> Vec<String> {
        let bogus = match key {
            "hidden_pages" | "hidden_settings_tabs" => serde_json::json!(["?"]),
            _ => serde_json::json!("?"),
        };
        let err = parse(&serde_json::json!({ key: bogus }).to_string()).unwrap_err();
        let expected = err.split("expected").nth(1).expect(&err);
        let mut words: Vec<String> = expected
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        words.sort_unstable();
        words
    }

    #[test]
    fn the_registry_lists_every_accepted_value() {
        let mut keys: Vec<&str> = VALUES.iter().map(|(key, ..)| *key).collect();
        keys.dedup();
        for key in keys {
            assert!(KEYS.iter().any(|(known, _)| *known == key), "{key}");
            let mut listed: Vec<String> = VALUES
                .iter()
                .filter(|(k, ..)| *k == key)
                .map(|(_, word, _)| (*word).to_owned())
                .collect();
            listed.sort_unstable();
            assert_eq!(
                accepted_words(key),
                listed,
                "{key}: list a new value in VALUES; never remove or rename one"
            );
        }
        for (key, word, since) in VALUES {
            let (_, key_since) = KEYS.iter().find(|(k, _)| k == key).unwrap();
            assert!(version(since) >= version(key_since), "{key}: {word}");
        }
    }

    /// A file written for a released Plumed keeps parsing on every newer
    /// one. Each fixture is that version's full policy, frozen: never edit
    /// it, add the next version's instead.
    #[test]
    #[cfg_attr(windows, ignore = "the fixtures hold Unix paths")]
    fn every_released_policy_still_parses() {
        let dir = manifest_dir().join("tests/fixtures/policy");
        let mut fixtures: Vec<(Version, PathBuf)> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| {
                let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
                (version(&name), path)
            })
            .collect();
        fixtures.sort();
        let versions: Vec<&Version> = fixtures.iter().map(|(v, _)| v).collect();
        let changes = KEYS
            .iter()
            .map(|(_, since)| *since)
            .chain(VALUES.iter().map(|(.., since)| *since))
            .chain(
                RETIRED
                    .iter()
                    .flat_map(|retired| [retired.since, retired.retired_in]),
            );
        for changed in changes {
            assert!(
                versions.contains(&&version(changed)),
                "keys changed in {changed}: add tests/fixtures/policy/{changed}.json"
            );
        }
        for (release, path) in &fixtures {
            let content = std::fs::read_to_string(path).unwrap();
            let file: Map<String, Value> = serde_json::from_str(&content).unwrap();
            let mut keys: Vec<&str> = file.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                keys_of(release),
                "{release}.json must use every key of {release}"
            );
            let (_, warnings) = parse(&content).unwrap_or_else(|e| panic!("{release}: {e}"));
            let retired = RETIRED.iter().filter(|r| file.contains_key(r.key)).count();
            assert_eq!(warnings.len(), retired, "{release}: {warnings:?}");
        }
    }

    #[test]
    fn unknown_keys_are_all_named_with_the_running_version() {
        let err =
            parse(r#"{"allow_phone_mic": false, "allow_telemetrie": false, "zz": 1}"#).unwrap_err();
        assert!(err.starts_with(r#"unknown key "allow_telemetrie", "zz": Plumed "#));
        assert!(err.contains(env!("CARGO_PKG_VERSION")));
        let err = parse(r#"{"hidden_pages": ["home"]}"#).unwrap_err();
        assert!(
            err.starts_with("hidden_pages: unknown variant `home`"),
            "{err}"
        );
        assert!(err.ends_with(&newer_or_typo()));
        let err = parse(r#"{"allow_local_api": "no"}"#).unwrap_err();
        assert!(err.starts_with("allow_local_api: invalid type"), "{err}");
    }

    #[test]
    fn allow_telemetry_becomes_the_refusal_unless_it_contradicts_telemetry() {
        let refusal = r#""no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics""#;
        let (_, warnings) = parse(r#"{"allow_telemetry": false}"#).unwrap();
        assert_eq!(
            warnings,
            [format!("Administrator policy: allow_telemetry is deprecated, write \"telemetry\": {refusal} instead")]
        );
        let never = |content: &str| parse(content).unwrap().0.telemetry;
        assert_eq!(
            never(r#"{"allow_telemetry": false}"#),
            TelemetryFrequency::Never
        );
        assert_eq!(
            never(&format!(
                r#"{{"allow_telemetry": false, "telemetry": {refusal}}}"#
            )),
            TelemetryFrequency::Never
        );
        assert_eq!(
            never(r#"{"allow_telemetry": false, "telemetry": "daily"}"#),
            TelemetryFrequency::Never
        );
        assert_eq!(
            parse(r#"{"allow_telemetry": false, "telemetry": "weekly"}"#).unwrap_err(),
            "allow_telemetry: deprecated, contradicts telemetry"
        );
        assert!(parse(r#"{"allow_telemetry": false, "telemetry": 3}"#).is_err());
        assert!(parse(r#"{"allow_telemetry": "false"}"#).is_err());
        let (policy, warnings) =
            parse(r#"{"allow_telemetry": true, "telemetry": "weekly"}"#).unwrap();
        assert_eq!(policy.telemetry, TelemetryFrequency::Weekly);
        assert_eq!(
            warnings,
            ["Administrator policy: allow_telemetry ignored (deprecated, see telemetry)"]
        );
    }

    /// The website's tables (`deploiement.md`) list every current key with
    /// its version, and every retired key with both versions.
    #[test]
    fn the_documentation_lists_every_key_with_its_versions() {
        let doc = std::fs::read_to_string(
            manifest_dir().join("../website/src/content/docs/docs/deploiement.md"),
        )
        .unwrap();
        let rows: Vec<Vec<&str>> = doc
            .lines()
            .filter(|line| line.starts_with("| `"))
            .map(|line| line.split('|').map(str::trim).skip(1).collect())
            .collect();
        let row = |key: &str| {
            rows.iter()
                .find(|cells| cells[0] == format!("`{key}`"))
                .unwrap_or_else(|| panic!("deploiement.md has no row for {key}"))
        };
        for (key, since) in KEYS {
            assert_eq!(row(key)[1], *since, "{key}");
        }
        // A value newer than its key says so in the Type column.
        for (key, word, since) in VALUES {
            let (_, key_since) = KEYS.iter().find(|(k, _)| k == key).unwrap();
            if since != key_since {
                let note = format!("`\"{word}\"` (depuis {since})");
                assert!(row(key)[2].contains(&note), "{key}: write {note}");
            }
        }
        for retired in RETIRED {
            let cells = row(retired.key);
            assert_eq!(
                (cells[1], cells[2]),
                (retired.since, retired.retired_in),
                "{}",
                retired.key
            );
        }
        assert_eq!(rows.len(), KEYS.len() + RETIRED.len());
    }

    /// Every policy example of the website parses, and the recommended one
    /// (with `TODO` placeholders) lists every current key.
    #[test]
    fn the_documented_policies_are_valid() {
        let doc = std::fs::read_to_string(
            manifest_dir().join("../website/src/content/docs/docs/deploiement.md"),
        )
        .unwrap();
        let mut recommended = 0;
        for block in doc.split("```json\n").skip(1) {
            let block = block.split("```").next().unwrap();
            let keys: Map<String, Value> = serde_json::from_str(block).unwrap();
            if !keys
                .keys()
                .any(|key| KEYS.iter().any(|(known, _)| known == key))
            {
                continue; // a preset or an /api/health answer
            }
            if block.contains("TODO") {
                let listed: Vec<&str> = keys.keys().map(String::as_str).collect();
                let mut current: Vec<&str> = KEYS.iter().map(|(key, _)| *key).collect();
                current.sort_unstable();
                assert_eq!(listed, current, "the recommended policy lists every key");
                recommended += 1;
            } else if let Err(e) = parse(block) {
                panic!("{e} in\n{block}");
            }
        }
        assert_eq!(recommended, 1);
    }
}
