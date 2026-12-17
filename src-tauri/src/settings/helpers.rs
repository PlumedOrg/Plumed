use super::types::DEFAULT_AUDIO_SPEED_PERCENT;

// "all" shows every dictation. Anything else is "off", including the legacy
// "command" and "command_llm" values: those only covered the removed Command
// and Prompt modes, so they never showed a plain dictation.
pub fn normalize_result_panel_mode(mode: &str) -> &'static str {
    match mode {
        "all" => "all",
        _ => "off",
    }
}

pub fn normalize_theme(theme: &str) -> &'static str {
    match theme {
        "system" => "system",
        "light" => "light",
        _ => "dark",
    }
}

pub fn migrate_legacy_paste_method(settings: &mut serde_json::Value) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    if matches!(
        object
            .get("paste_method")
            .and_then(serde_json::Value::as_str),
        Some("none" | "None")
    ) {
        object.insert("paste_method".to_string(), "ctrl_v".into());
        object.insert("auto_insert".to_string(), false.into());
    }
}

/// Plumed fork: settings saved while the audio speed defaulted to 60% move
/// to the new default (80%, better on the UltiMed v1 benchmark), once. The
/// flag makes a later choice of 60 stick. Other values stay.
pub fn migrate_audio_speed_default(settings: &mut serde_json::Value) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    if object.contains_key("audio_speed_80_migrated") {
        return;
    }
    if object
        .get("audio_speed_percent")
        .and_then(serde_json::Value::as_u64)
        == Some(60)
    {
        object.insert(
            "audio_speed_percent".to_string(),
            DEFAULT_AUDIO_SPEED_PERCENT.into(),
        );
    }
    object.insert("audio_speed_80_migrated".to_string(), true.into());
}

/// Plumed fork: settings saved before the cancel shortcut defaulted to c
/// move from an old default to c, once: escape (the previous default), or
/// ctrl+backspace (the one before) when it was never migrated to escape. The
/// flag makes a later choice of escape stick. Custom values stay.
pub fn migrate_cancel_shortcut_default(settings: &mut serde_json::Value) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    if object.contains_key("cancel_shortcut_c_migrated") {
        return;
    }
    let migrated_to_escape = object.contains_key("cancel_shortcut_escape_migrated");
    let old_default = match object
        .get("cancel_shortcut")
        .and_then(serde_json::Value::as_str)
    {
        Some("escape") => true,
        Some("ctrl+backspace") => !migrated_to_escape,
        _ => false,
    };
    if old_default {
        object.insert("cancel_shortcut".to_string(), "c".into());
    }
    object.remove("cancel_shortcut_escape_migrated");
    object.insert("cancel_shortcut_c_migrated".to_string(), true.into());
}

/// Plumed fork: whether every key of `cancel` is in `record` (record
/// shift+escape, cancel escape), so starting a recording would cancel it.
pub fn cancel_inside_record(record: &str, cancel: &str) -> bool {
    let record = crate::shortcuts::parse_binding_keys(record);
    let cancel = crate::shortcuts::parse_binding_keys(cancel);
    !cancel.is_empty() && cancel.iter().all(|key| record.contains(key))
}

/// Plumed fork: blanks a cancel shortcut inside the record one (see
/// [`cancel_inside_record`]); true when it did.
pub fn blank_cancel_inside_record(settings: &mut super::AppSettings) -> bool {
    if !cancel_inside_record(&settings.record_shortcut, &settings.cancel_shortcut) {
        return false;
    }
    settings.cancel_shortcut.clear();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_audio_speed_moves_to_80_once() {
        let mut old = serde_json::json!({"audio_speed_percent": 60});
        migrate_audio_speed_default(&mut old);
        assert_eq!(old["audio_speed_percent"], 80);
        assert_eq!(old["audio_speed_80_migrated"], true);

        let mut chosen_again = serde_json::json!({
            "audio_speed_percent": 60,
            "audio_speed_80_migrated": true,
        });
        migrate_audio_speed_default(&mut chosen_again);
        assert_eq!(chosen_again["audio_speed_percent"], 60);

        let mut custom = serde_json::json!({"audio_speed_percent": 100});
        migrate_audio_speed_default(&mut custom);
        assert_eq!(custom["audio_speed_percent"], 100);
    }

    #[test]
    fn old_default_cancel_shortcuts_move_to_c_once() {
        let mut escape = serde_json::json!({
            "cancel_shortcut": "escape",
            "cancel_shortcut_escape_migrated": true,
        });
        migrate_cancel_shortcut_default(&mut escape);
        assert_eq!(escape["cancel_shortcut"], "c");
        assert_eq!(escape["cancel_shortcut_c_migrated"], true);
        assert!(escape.get("cancel_shortcut_escape_migrated").is_none());

        let mut oldest = serde_json::json!({"cancel_shortcut": "ctrl+backspace"});
        migrate_cancel_shortcut_default(&mut oldest);
        assert_eq!(oldest["cancel_shortcut"], "c");

        let mut chosen = serde_json::json!({
            "cancel_shortcut": "ctrl+backspace",
            "cancel_shortcut_escape_migrated": true,
        });
        migrate_cancel_shortcut_default(&mut chosen);
        assert_eq!(chosen["cancel_shortcut"], "ctrl+backspace");

        let mut chosen_again = serde_json::json!({
            "cancel_shortcut": "escape",
            "cancel_shortcut_c_migrated": true,
        });
        migrate_cancel_shortcut_default(&mut chosen_again);
        assert_eq!(chosen_again["cancel_shortcut"], "escape");

        let mut custom = serde_json::json!({"cancel_shortcut": "ctrl+x"});
        migrate_cancel_shortcut_default(&mut custom);
        assert_eq!(custom["cancel_shortcut"], "ctrl+x");
    }

    #[test]
    fn cancel_made_of_record_keys_is_blanked() {
        let mut settings = crate::settings::AppSettings {
            record_shortcut: "ctrl+alt+c".to_string(),
            ..Default::default()
        };
        assert!(blank_cancel_inside_record(&mut settings));
        assert_eq!(settings.cancel_shortcut, "");
        // Already blank: nothing to do
        assert!(!blank_cancel_inside_record(&mut settings));
    }

    #[test]
    fn cancel_with_a_key_outside_record_is_kept() {
        assert!(!cancel_inside_record("ctrl+space", "escape"));
        assert!(!cancel_inside_record("escape", "shift+escape"));
        assert!(cancel_inside_record("escape", "escape"));
        assert!(!cancel_inside_record("shift+escape", ""));
    }

    #[test]
    fn valid_result_panel_modes_are_kept() {
        for mode in ["off", "all"] {
            assert_eq!(normalize_result_panel_mode(mode), mode);
        }
    }

    #[test]
    fn legacy_and_unknown_result_panel_modes_fall_back_to_off() {
        for mode in ["command", "command_llm", "commands", "", "All"] {
            assert_eq!(normalize_result_panel_mode(mode), "off");
        }
    }

    #[test]
    fn valid_themes_are_kept() {
        for theme in ["system", "dark", "light"] {
            assert_eq!(normalize_theme(theme), theme);
        }
    }

    #[test]
    fn unknown_themes_fall_back_to_dark() {
        for theme in ["purple", "", "Dark"] {
            assert_eq!(normalize_theme(theme), "dark");
        }
    }
}
