//! Plumed fork (written with Claude Code): keeps the medical dictation rules
//! seeded at install (see `medical::dictation_rules`) up to date with the
//! bundled ones, at each startup, without touching the user's own work:
//!
//! - a seeded rule the user never edited (same id, trigger, replacement and
//!   post-conversion flag as a version Plumed offered) gets the bundled
//!   trigger, replacement and flag, or is removed when the bundled rules
//!   dropped it (its "enabled" switch and name are kept);
//! - a bundled rule never offered before is added, after the bundled rule
//!   that precedes it (the rules run in order);
//! - an edited rule, or one the user deleted, stays as it is.
//!
//! What was offered is remembered as a snapshot of the bundled rules. Installs
//! made before the snapshot existed are compared to every past version of the
//! bundled rules instead (`past_dictation_rules.json`, frozen: generated once
//! from the git history, never needs updating).

use super::types::{FormattingRule, MatchMode};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A default rule as Plumed offered it: what tells an untouched rule from an edited one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfferedRule {
    pub id: String,
    pub trigger: String,
    pub replacement: String,
    /// Part of the offered identity so a flag-only update reaches untouched rules.
    /// Snapshots written before this field existed default to false.
    #[serde(default)]
    pub after_number_conversion: bool,
}

impl OfferedRule {
    fn of(rule: &FormattingRule) -> Self {
        Self {
            id: rule.id.clone(),
            trigger: rule.trigger.clone(),
            replacement: rule.replacement.clone(),
            after_number_conversion: rule.after_number_conversion,
        }
    }

    fn matches(&self, rule: &FormattingRule) -> bool {
        self.id == rule.id
            && self.trigger == rule.trigger
            && self.replacement == rule.replacement
            && self.after_number_conversion == rule.after_number_conversion
    }
}

const PAST: &str = include_str!("../../medical-data/regex-fixes/past_dictation_rules.json");

/// Every default rule shipped before the snapshot existed, as `[id, trigger, replacement]`.
fn past_defaults() -> Vec<OfferedRule> {
    serde_json::from_str::<Vec<(String, String, String)>>(PAST)
        .unwrap_or_else(|e| {
            log::warn!("Could not parse the past dictation rules: {e}");
            Vec::new()
        })
        .into_iter()
        .map(|(id, trigger, replacement)| OfferedRule {
            id,
            trigger,
            replacement,
            after_number_conversion: false,
        })
        .collect()
}

/// Brings `rules` up to date with the bundled `defaults`, given what was
/// offered before (`None` for an install made before the snapshot existed).
/// Returns the new snapshot.
///
/// Example: offered `[A: "virgule" → ","]`, rules `[A: "virgule" → ","]`,
/// defaults `[A: "vie?rgule" → ",", B: "tiret" → "-"]` gives the rules
/// `[A: "vie?rgule" → ",", B: "tiret" → "-"]`. Had the user edited A or
/// deleted it, A would stay edited or deleted, and B would still be added.
pub fn update(
    rules: &mut Vec<FormattingRule>,
    offered: Option<&[OfferedRule]>,
    defaults: &[FormattingRule],
) -> Vec<OfferedRule> {
    let past;
    let offered = match offered {
        Some(offered) => offered,
        None => {
            past = past_defaults();
            &past
        }
    };
    let untouched = |rule: &FormattingRule| offered.iter().any(|o| o.matches(rule));

    rules.retain_mut(|rule| {
        if !untouched(rule) {
            return true;
        }
        match defaults.iter().find(|d| d.id == rule.id) {
            Some(default) => {
                rule.trigger = default.trigger.clone();
                rule.replacement = default.replacement.clone();
                rule.match_mode = MatchMode::Regex;
                rule.after_number_conversion = default.after_number_conversion;
                true
            }
            None => false,
        }
    });

    let offered_ids: HashSet<&str> = offered.iter().map(|o| o.id.as_str()).collect();
    for (index, default) in defaults.iter().enumerate() {
        if offered_ids.contains(default.id.as_str()) || rules.iter().any(|r| r.id == default.id) {
            continue;
        }
        // after the closest preceding bundled rule the user has, else before
        // the first bundled rule they have, else at the end
        let after_previous = defaults[..index]
            .iter()
            .rev()
            .find_map(|d| rules.iter().position(|r| r.id == d.id))
            .map(|at| at + 1);
        let before_first = || {
            rules
                .iter()
                .position(|r| defaults.iter().any(|d| d.id == r.id))
        };
        let at = after_previous.or_else(before_first).unwrap_or(rules.len());
        rules.insert(at, default.clone());
    }

    defaults.iter().map(OfferedRule::of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, trigger: &str, replacement: &str) -> FormattingRule {
        FormattingRule {
            id: id.to_string(),
            trigger: trigger.to_string(),
            replacement: replacement.to_string(),
            enabled: true,
            match_mode: MatchMode::Regex,
            name: None,
            after_number_conversion: false,
        }
    }

    fn offered(rules: &[FormattingRule]) -> Vec<OfferedRule> {
        rules.iter().map(OfferedRule::of).collect()
    }

    fn summary(rules: &[FormattingRule]) -> Vec<(&str, &str)> {
        rules
            .iter()
            .map(|r| (r.id.as_str(), r.trigger.as_str()))
            .collect()
    }

    #[test]
    fn untouched_rules_follow_the_bundled_ones_edited_ones_stay() {
        let before = [
            rule("a", "virgule", ","),
            rule("b", "tiret", "-"),
            rule("c", "old", "x"),
        ];
        let mut rules = vec![
            FormattingRule {
                enabled: false,
                ..before[0].clone()
            },
            rule("b", "tiret|trait", "-"), // edited by the user
            before[2].clone(),
            rule("mine", "foo", "bar"),
        ];
        let defaults = [rule("a", "vie?rgule", ","), rule("b", "tirets?", "-")];
        let snapshot = update(&mut rules, Some(&offered(&before)), &defaults);
        // "c" was dropped from the bundled rules and never edited: removed
        assert_eq!(
            summary(&rules),
            vec![("a", "vie?rgule"), ("b", "tiret|trait"), ("mine", "foo")]
        );
        assert!(!rules[0].enabled, "the switch is the user's");
        assert_eq!(snapshot, offered(&defaults));
    }

    #[test]
    fn new_bundled_rules_are_added_in_place_deleted_ones_stay_deleted() {
        let before = [rule("a", "1", ""), rule("b", "2", ""), rule("c", "3", "")];
        // the user deleted "b"
        let mut rules = vec![rule("mine", "x", ""), before[0].clone(), before[2].clone()];
        let defaults = [
            rule("new0", "0", ""),
            rule("a", "1", ""),
            rule("b", "2", ""),
            rule("new1", "1.5", ""),
            rule("c", "3", ""),
        ];
        update(&mut rules, Some(&offered(&before)), &defaults);
        let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["mine", "new0", "a", "new1", "c"]);
    }

    #[test]
    fn nothing_changes_when_the_bundled_rules_did_not() {
        let defaults = [rule("a", "1", ""), rule("b", "2", "")];
        let mut rules = vec![rule("b", "2", ""), rule("a", "edited", "")];
        update(&mut rules, Some(&offered(&defaults)), &defaults);
        assert_eq!(summary(&rules), vec![("b", "2"), ("a", "edited")]);
    }

    #[test]
    fn only_untouched_rules_follow_post_conversion_flag_changes() {
        let before = [rule("a", "un", "1"), rule("b", "une", "1")];
        let mut edited = before[1].clone();
        edited.trigger = "edited".to_string();
        let mut rules = vec![before[0].clone(), edited];
        let mut default_a = before[0].clone();
        default_a.after_number_conversion = true;
        let mut default_b = before[1].clone();
        default_b.after_number_conversion = true;
        let defaults = [default_a, default_b];

        update(&mut rules, Some(&offered(&before)), &defaults);

        assert!(rules[0].after_number_conversion);
        assert_eq!(rules[1].trigger, "edited");
        assert!(!rules[1].after_number_conversion);
    }

    #[test]
    fn offered_snapshots_without_the_phase_field_remain_ordinary() {
        let offered: OfferedRule =
            serde_json::from_str(r#"{"id":"a","trigger":"un","replacement":"1"}"#).unwrap();
        assert!(!offered.after_number_conversion);
    }

    /// An install seeded with UltiMed rules v2.1.7 (Plumed 1.4.0, before the
    /// snapshot) gets the v2.1.8 "viagule" and "sots de lignes" fixes.
    #[test]
    fn installs_before_the_snapshot_get_the_fixes() {
        let past = past_defaults();
        assert!(past.len() > 100);
        let old = |trigger_part: &str| {
            past.iter()
                .rev()
                .find(|o| o.trigger.contains(trigger_part))
                .map(|o| rule(&o.id, &o.trigger, &o.replacement))
                .unwrap()
        };
        let (comma, line_break) = (old("viandules"), old("(?:saut|sceau)\\sde"));
        let mut rules = vec![comma.clone(), line_break.clone()];
        let defaults = crate::medical::default_formatting_rules();
        update(&mut rules, None, &defaults);
        // by id: the rules added since then are inserted among them
        let trigger_of = |id: &str| {
            rules
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.trigger.clone())
                .unwrap()
        };
        let comma_trigger = trigger_of(&comma.id);
        assert!(comma_trigger.contains("viagules?"), "{comma_trigger}");
        let line_break_trigger = trigger_of(&line_break.id);
        assert!(line_break_trigger.contains("sots?"), "{line_break_trigger}");
        // every other bundled rule was offered before (ids in the past
        // versions), so it is not re-added after the user deleted it
        let past_ids: HashSet<&str> = past.iter().map(|o| o.id.as_str()).collect();
        let new_ids = defaults
            .iter()
            .filter(|d| !past_ids.contains(d.id.as_str()))
            .count();
        assert_eq!(rules.len(), 2 + new_ids);
    }
}
