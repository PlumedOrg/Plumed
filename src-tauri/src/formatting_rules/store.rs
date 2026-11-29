use super::default_rules::{self, OfferedRule};
use super::types::FormattingSettings;
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

const STORE_FILE: &str = "formatting_rules.json";
const SETTINGS_KEY: &str = "settings";
/// Plumed: the bundled dictation rules as last offered (see `default_rules`),
/// kept beside the settings so the UI, exports and imports never carry it.
const OFFERED_KEY: &str = "offered_default_rules";

/// Plumed: forgets the user's formatting rules and options; the next start
/// seeds the bundled dictation rules again, like a first launch.
pub fn clear(app: &AppHandle) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    store.clear();
    store.save().map_err(|e| e.to_string())
}

/// Load formatting settings from the store
pub fn load(app: &AppHandle) -> Result<FormattingSettings, String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;

    match store.get(SETTINGS_KEY) {
        Some(value) => serde_json::from_value::<FormattingSettings>(value)
            .map_err(|e| format!("Failed to parse formatting settings: {}", e)),
        None => Ok(FormattingSettings::default()),
    }
}

/// Plumed fork: the rules the settings UI or an import may save. A
/// replacement may hold line breaks and tabs, no other control character.
fn validate(settings: &FormattingSettings) -> Result<(), String> {
    use crate::utils::user_text::{check_entry_count, has_unsafe_chars_besides_lines};
    check_entry_count(settings.rules.len(), "formatting rules")?;
    match settings
        .rules
        .iter()
        .find(|rule| has_unsafe_chars_besides_lines(&rule.replacement))
    {
        Some(rule) => Err(format!(
            "Formatting rule \"{}\": the replacement contains control characters",
            rule.trigger.escape_debug()
        )),
        None => Ok(()),
    }
}

/// Save formatting settings to the store
pub fn save(app: &AppHandle, settings: &FormattingSettings) -> Result<(), String> {
    validate(settings)?;
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;

    let value = serde_json::to_value(settings)
        .map_err(|e| format!("Failed to serialize formatting settings: {}", e))?;

    store.set(SETTINGS_KEY, value);

    Ok(())
}

/// Plumed: brings the seeded dictation rules up to date with the bundled
/// ones (see `default_rules`), at startup. Saves only what changed.
pub fn update_default_rules(app: &AppHandle) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    let offered: Option<Vec<OfferedRule>> = store
        .get(OFFERED_KEY)
        .and_then(|value| serde_json::from_value(value).ok());
    let mut settings = load(app)?;
    let before = settings.rules.clone();
    let snapshot = default_rules::update(
        &mut settings.rules,
        offered.as_deref(),
        &crate::medical::default_formatting_rules(),
    );
    if settings.rules != before {
        log::info!(
            "Dictation rules updated: {} rules before, {} now",
            before.len(),
            settings.rules.len()
        );
        save(app, &settings)?;
    }
    if offered.as_ref() != Some(&snapshot) {
        let value = serde_json::to_value(&snapshot).map_err(|e| e.to_string())?;
        store.set(OFFERED_KEY, value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatting_rules::types::FormattingRule;

    fn with_replacement(replacement: &str) -> FormattingSettings {
        FormattingSettings {
            rules: vec![FormattingRule {
                trigger: "à la ligne".to_string(),
                replacement: replacement.to_string(),
                ..FormattingRule::default()
            }],
            ..FormattingSettings::default()
        }
    }

    #[test]
    fn replacements_keep_line_breaks_but_no_control_key() {
        assert!(validate(&with_replacement("\n-HD :\tok\n")).is_ok());
        assert!(validate(&with_replacement("ok\u{8}\u{8}")).is_err());
        assert!(validate(&with_replacement("\u{16}")).is_err());
    }

    /// The UltiMed dictation rules seeded on a fresh install stay savable.
    #[test]
    fn default_rules_are_valid() {
        assert!(validate(&FormattingSettings::default()).is_ok());
    }
}
