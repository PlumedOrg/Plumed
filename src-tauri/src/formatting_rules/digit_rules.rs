//! Plumed fork: the formatting rules run before the number conversion, since
//! many need the spoken words ("deux points" must not become "2 points").
//! Rules about digits ("J 5" gives "J5") then miss the digits the conversion
//! writes ("J cinq" becomes "J 5" only after them), so those rules run a
//! second time on the converted text. The conversion only adds digits, so
//! rules whose trigger cannot match a digit would find nothing new.

use super::formatter::apply_custom_rule;
use super::types::{FormattingRule, MatchMode};

/// Whether `rule` can match a digit: its trigger contains one, or, for a
/// regex, `\d` (character classes like `[0-9]` contain a digit anyway).
fn can_match_digits(rule: &FormattingRule) -> bool {
    rule.trigger.chars().any(|c| c.is_ascii_digit())
        || (rule.match_mode == MatchMode::Regex && rule.trigger.contains("\\d"))
}

/// Applies again, in order, the enabled rules that can match a digit.
pub(super) fn rerun_digit_rules(text: String, rules: &[FormattingRule]) -> String {
    rules
        .iter()
        .filter(|rule| rule.enabled && !rule.trigger.is_empty() && can_match_digits(rule))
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
    fn disabled_rules_do_not_rerun() {
        let mut off = rule(r"\d", MatchMode::Regex);
        off.enabled = false;
        assert_eq!(rerun_digit_rules("J 5".to_string(), &[off]), "J 5");
    }
}
