//! Plumed fork: ordinary formatting rules run before number conversion, since
//! many need the spoken words ("deux points" must not become "2 points").
//! Two kinds of rules run later, in file order: rules flagged
//! `after_number_conversion` always run there, and digit-capable rules rerun
//! only when conversion changed the text ("J cinq" gives "J 5", then "J5").
//! The flagged phase also runs when conversion is disabled or changes nothing,
//! so an already numeric input such as "un à 2" is not missed.

use super::formatter::apply_custom_rule;
use super::types::{FormattingRule, MatchMode};

/// Whether `rule` can match a digit: its trigger contains one, or, for a
/// regex, `\d` (character classes like `[0-9]` contain a digit anyway).
fn can_match_digits(rule: &FormattingRule) -> bool {
    rule.trigger.chars().any(|c| c.is_ascii_digit())
        || (rule.match_mode == MatchMode::Regex && rule.trigger.contains("\\d"))
}

/// Whether the rule belongs to the post-conversion phase for this input.
fn runs_post_conversion(rule: &FormattingRule, conversion_changed: bool) -> bool {
    rule.enabled
        && !rule.trigger.is_empty()
        && (rule.after_number_conversion || (conversion_changed && can_match_digits(rule)))
}

/// Applies the post-conversion rules in file order. Flagged rules always run;
/// ordinary digit-capable rules retain their conditional second pass.
pub(super) fn apply_post_conversion_rules(
    text: String,
    rules: &[FormattingRule],
    conversion_changed: bool,
) -> String {
    rules
        .iter()
        .filter(|rule| runs_post_conversion(rule, conversion_changed))
        .fold(text, |text, rule| {
            apply_custom_rule(&text, &rule.trigger, &rule.replacement, &rule.match_mode)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(trigger: &str, match_mode: MatchMode) -> FormattingRule {
        FormattingRule {
            trigger: trigger.to_string(),
            replacement: "x".to_string(),
            enabled: true,
            match_mode,
            ..FormattingRule::default()
        }
    }

    #[test]
    fn only_rules_able_to_match_a_digit_rerun() {
        assert!(can_match_digits(&rule(r"\bJ\s+(\d+)", MatchMode::Regex)));
        assert!(can_match_digits(&rule("[0-9]+ ans", MatchMode::Regex)));
        assert!(can_match_digits(&rule("3 points", MatchMode::Smart)));
        assert!(!can_match_digits(&rule(
            r"\bdeux points\b",
            MatchMode::Regex
        )));
        assert!(!can_match_digits(&rule(r"\d", MatchMode::Exact)));
    }

    #[test]
    fn disabled_rules_do_not_run_post_conversion() {
        let mut off = rule(r"\d", MatchMode::Regex);
        off.enabled = false;
        off.after_number_conversion = true;
        assert_eq!(
            apply_post_conversion_rules("J 5".to_string(), &[off], false),
            "J 5"
        );
    }

    #[test]
    fn flagged_rules_run_even_without_a_conversion_change() {
        let mut flagged = rule(r"\b[Uu]n(\s+à\s+\d)", MatchMode::Regex);
        flagged.replacement = "1$1".to_string();
        flagged.after_number_conversion = true;
        assert_eq!(
            apply_post_conversion_rules("un à 2".to_string(), &[flagged.clone()], false),
            "1 à 2"
        );
        assert_eq!(
            apply_post_conversion_rules("un à deux".to_string(), &[flagged], false),
            "un à deux"
        );
    }

    #[test]
    fn ordinary_digit_rules_still_require_a_conversion_change() {
        let mut ordinary = rule(r"\bJ\s+(\d+)", MatchMode::Regex);
        ordinary.replacement = "J$1".to_string();
        assert_eq!(
            apply_post_conversion_rules("J 5".to_string(), &[ordinary.clone()], false),
            "J 5"
        );
        assert_eq!(
            apply_post_conversion_rules("J 5".to_string(), &[ordinary], true),
            "J5"
        );
    }
}
