use serde::{Deserialize, Deserializer, Serialize};

/// The matching strategy for a formatting rule
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    /// Case-insensitive matching with surrounding punctuation handling
    #[default]
    Smart,
    /// Literal string replacement, case-sensitive
    Exact,
    /// User-provided regex pattern with capture group support
    Regex,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A single formatting rule that defines a find/replace operation
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct FormattingRule {
    /// Unique identifier for the rule
    pub id: String,
    /// The text to search for (trigger text or regex pattern)
    pub trigger: String,
    /// The text to replace with (can be multi-line, supports $1/$2 in regex mode)
    pub replacement: String,
    /// Whether the rule is currently active
    pub enabled: bool,
    /// The matching strategy (smart, exact, or regex)
    pub match_mode: MatchMode,
    /// Optional display name shown in the collapsed view in place of the trigger pattern.
    /// `None` means "fallback on trigger". Empty strings are normalized to `None` by the frontend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Run only in the post-number-conversion phase, never in the ordinary rule pass.
    /// That phase runs even when conversion changes nothing or is disabled.
    #[serde(default, skip_serializing_if = "is_false")]
    pub after_number_conversion: bool,
}

/// Intermediate struct for backward-compatible deserialization
/// Handles both old format (exact_match: bool) and new format (match_mode: MatchMode)
#[derive(Deserialize)]
struct FormattingRuleRaw {
    id: String,
    trigger: String,
    replacement: String,
    enabled: bool,
    #[serde(default)]
    match_mode: Option<MatchMode>,
    #[serde(default)]
    exact_match: Option<bool>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    after_number_conversion: bool,
}

impl From<FormattingRuleRaw> for FormattingRule {
    fn from(raw: FormattingRuleRaw) -> Self {
        let match_mode = raw.match_mode.unwrap_or(match raw.exact_match {
            Some(true) => MatchMode::Exact,
            Some(false) | None => MatchMode::Smart,
        });
        FormattingRule {
            id: raw.id,
            trigger: raw.trigger,
            replacement: raw.replacement,
            enabled: raw.enabled,
            match_mode,
            name: raw.name,
            after_number_conversion: raw.after_number_conversion,
        }
    }
}

impl<'de> Deserialize<'de> for FormattingRule {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = FormattingRuleRaw::deserialize(deserializer)?;
        Ok(FormattingRule::from(raw))
    }
}

/// Built-in formatting options (toggles)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BuiltInOptions {
    /// Maximum word count for short text correction (0 = disabled, 1-5 = threshold)
    #[serde(deserialize_with = "super::helpers::deserialize_short_text_correction")]
    pub short_text_correction: usize,
    /// Add a space before ? and !
    pub space_before_punctuation: bool,
    /// Add a trailing space at the end of each transcription
    pub trailing_space: bool,
    /// Convert numbers written in letters to digits (e.g., "one" -> "1")
    pub convert_text_numbers: bool,
    /// Language for text-to-number conversion (e.g., "fr", "en")
    pub text_numbers_language: String,
    /// Threshold for text-to-number conversion (0.0 to 1.0)
    pub text_numbers_threshold: f64,
    /// Plumed: fix French drug names and medical terms (bundled rules)
    pub medical_fixes: bool,
    /// Plumed: boost the bundled French medical phrase list while decoding
    pub phrase_boosting: bool,
    /// Plumed: phrase boosting weight replacing the list's default, `None`
    /// keeps the list's (see `DefaultOverrides`)
    pub phrase_boost_weight: Option<f32>,
    /// Plumed: phrase boosting min-p (margin) replacing the list's default
    pub phrase_boost_minp: Option<f32>,
    /// Plumed: re-score sound-alike medical words on the audio (confusion groups)
    pub confusion_rescoring: bool,
    /// Plumed: apply Grammalecte's fixes of the chosen rules (grammar step, last)
    pub grammar: bool,
    /// Plumed: write the DCIs (active substances) in capitals ("PARACÉTAMOL")
    pub dci_capitals: bool,
    /// Plumed: follow a brand with its substances ("Doliprane® (PARACÉTAMOL)")
    pub brand_dci: bool,
}

impl BuiltInOptions {
    /// The user's phrase boosting weight and min-p, for the list parser.
    pub fn boost_overrides(&self) -> crate::engine::phrase_boost::list::DefaultOverrides {
        crate::engine::phrase_boost::list::DefaultOverrides {
            weight: self.phrase_boost_weight,
            minp: self.phrase_boost_minp,
        }
    }
}

impl Default for BuiltInOptions {
    fn default() -> Self {
        Self {
            short_text_correction: 3,
            // Plumed: French typography and digits from 2 up by default
            space_before_punctuation: true,
            trailing_space: true,
            convert_text_numbers: true,
            text_numbers_language: "fr".to_string(),
            text_numbers_threshold: 2.0,
            medical_fixes: true,
            phrase_boosting: true,
            phrase_boost_weight: None,
            phrase_boost_minp: None,
            confusion_rescoring: true,
            grammar: true,
            dci_capitals: true,
            brand_dci: true,
        }
    }
}

/// Complete formatting settings including built-in options and custom rules
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormattingSettings {
    pub built_in: BuiltInOptions,
    pub rules: Vec<FormattingRule>,
}

impl Default for FormattingSettings {
    /// Plumed: a fresh install starts with UltiMed's medical dictation rules.
    fn default() -> Self {
        Self {
            built_in: BuiltInOptions::default(),
            rules: crate::medical::default_formatting_rules(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_legacy_rule_without_optional_fields() {
        let json = r#"{
            "id": "abc",
            "trigger": "foo",
            "replacement": "bar",
            "enabled": true,
            "match_mode": "smart"
        }"#;
        let rule: FormattingRule = serde_json::from_str(json).unwrap();
        assert_eq!(rule.name, None);
        assert!(!rule.after_number_conversion);
    }

    #[test]
    fn deserialize_rule_with_name() {
        let json = r#"{
            "id": "abc",
            "trigger": "foo",
            "replacement": "bar",
            "enabled": true,
            "match_mode": "smart",
            "name": "Mon raccourci"
        }"#;
        let rule: FormattingRule = serde_json::from_str(json).unwrap();
        assert_eq!(rule.name, Some("Mon raccourci".to_string()));
    }

    #[test]
    fn after_number_conversion_survives_serde_roundtrip() {
        let json = r#"{
            "id": "abc",
            "trigger": "foo",
            "replacement": "bar",
            "enabled": true,
            "match_mode": "regex",
            "after_number_conversion": true
        }"#;
        let rule: FormattingRule = serde_json::from_str(json).unwrap();
        assert!(rule.after_number_conversion);
        let serialized = serde_json::to_string(&rule).unwrap();
        assert!(serialized.contains("\"after_number_conversion\":true"));
    }

    #[test]
    fn serialize_rule_without_optional_fields_omits_them() {
        let rule = FormattingRule {
            id: "abc".to_string(),
            trigger: "foo".to_string(),
            replacement: "bar".to_string(),
            enabled: true,
            match_mode: MatchMode::Smart,
            name: None,
            after_number_conversion: false,
        };
        let json = serde_json::to_string(&rule).unwrap();
        assert!(!json.contains("\"name\""));
        assert!(!json.contains("\"after_number_conversion\""));
    }
}
