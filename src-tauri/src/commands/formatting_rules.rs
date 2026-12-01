use crate::formatting_rules;
use tauri::{command, AppHandle};

#[command]
pub fn get_formatting_settings(
    app: AppHandle,
) -> Result<formatting_rules::FormattingSettings, String> {
    formatting_rules::load(&app)
}

#[command]
pub fn set_formatting_settings(
    app: AppHandle,
    settings: formatting_rules::FormattingSettings,
) -> Result<(), String> {
    let before = formatting_rules::load(&app).ok().map(|s| s.built_in);
    formatting_rules::save(&app, &settings)?;
    crate::medical::engine_lists::apply_settings(&app, before.as_ref(), &settings.built_in);
    crate::grammar::warm_up(&app);
    Ok(())
}

#[command]
pub fn validate_regex(pattern: String) -> Result<(), String> {
    formatting_rules::RuleRegex::new(&pattern).map(|_| ())
}
