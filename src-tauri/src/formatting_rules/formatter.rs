use super::rule_regex::RuleRegex;
use super::types::{FormattingSettings, MatchMode};
use crate::history::{PipelineStep, StepTrace};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use text2num::lang::Portuguese;
use text2num::{replace_numbers_in_text, Language};

/// Apply short text correction: for transcriptions with word count <= max_words,
/// remove trailing punctuation and lowercase first letter of Capitalized words.
/// Acronyms (ALL CAPS) and mixed-case words (iPhone) are preserved.
fn apply_short_text_correction(text: String) -> String {
    let mut result = text;

    // 1. Remove trailing punctuation
    if let Some(last_char) = result.chars().last() {
        if matches!(last_char, '.' | '!' | '?' | ',') {
            result.pop();
        }
    }

    // 2. Lowercase first letter of Capitalized words (not ALL CAPS, not mixedCase)
    result = result
        .split_whitespace()
        .map(|word| {
            let chars: Vec<char> = word.chars().collect();
            // Plumed fork: the whole rest of the word must be lowercase, so
            // that "DiGeorge" or "Prader-Willi" keep their capitals.
            if chars.len() >= 2
                && chars[0].is_uppercase()
                && chars[1].is_lowercase()
                && !chars[2..].iter().any(|c| c.is_uppercase())
            {
                // Pattern: "Hello" → "hello" (first uppercase + second lowercase)
                let mut lowered = String::new();
                for c in chars[0].to_lowercase() {
                    lowered.push(c);
                }
                lowered.extend(&chars[1..]);
                lowered
            } else {
                // "API", "iPhone", "ok", "I" → unchanged
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    result
}

/// Apply all formatting rules to a transcription text
pub fn apply_formatting(text: String, settings: &FormattingSettings) -> String {
    apply_formatting_traced(text, settings, &mut StepTrace::off())
}

/// `apply_formatting`, recording the text after each step in `trace` (Plumed).
/// Keep the step order described in the website page website/src/content/docs/docs/fonctionnalites/corrections.md in sync.
pub fn apply_formatting_traced(
    text: String,
    settings: &FormattingSettings,
    trace: &mut StepTrace,
) -> String {
    let mut result = text;

    // Plumed: fix drug names and medical terms first, on the raw model output
    if settings.built_in.medical_fixes {
        result = crate::medical::apply_medical_fixes(result);
    }
    trace.record(PipelineStep::ModelCorrections, &result);

    // 1. Short text correction (configurable threshold, 0 = disabled)
    let threshold = settings.built_in.short_text_correction;
    let word_count = result.split_whitespace().count();
    let is_short_text = if threshold > 0 && word_count > 0 && word_count <= threshold {
        result = apply_short_text_correction(result);
        true
    } else {
        false
    };
    trace.record(PipelineStep::ShortText, &result);

    // 2. Ordinary custom rules (find/replace with punctuation handling).
    // Flagged rules wait for the post-number-conversion phase below.
    for rule in &settings.rules {
        if rule.enabled && !rule.after_number_conversion && !rule.trigger.is_empty() {
            result = apply_custom_rule(&result, &rule.trigger, &rule.replacement, &rule.match_mode);
        }
    }
    // Plumed: rules cannot uppercase, so a paragraph they open after a period gets its capital here
    result = super::paragraph_capitals::capitalize_new_paragraphs(&result);
    trace.record(PipelineStep::FormattingRules, &result);

    // 3. Apply built-in option: space before ? and !
    if settings.built_in.space_before_punctuation {
        result = add_space_before_punctuation(&result);
    }

    // 4. Convert text numbers to digits, then run the post-conversion rules.
    // Flagged rules run even when conversion is disabled or leaves the text unchanged.
    let conversion_changed = if settings.built_in.convert_text_numbers {
        let converted = convert_text_numbers(
            &result,
            &settings.built_in.text_numbers_language,
            settings.built_in.text_numbers_threshold,
        );
        let changed = converted != result;
        result = converted;
        changed
    } else {
        false
    };
    result = super::digit_rules::apply_post_conversion_rules(
        result,
        &settings.rules,
        conversion_changed,
    );

    // 5. Apply built-in option: trailing space (skip for short texts inserted mid-sentence)
    if !is_short_text
        && settings.built_in.trailing_space
        && !result.ends_with(' ')
        && !result.ends_with('\n')
    {
        result.push(' ');
    }
    trace.record(PipelineStep::BuiltInFormatting, &result);

    result
}

/// Convert text numbers to digits (e.g., "one" -> "1")
fn convert_text_numbers(text: &str, language: &str, threshold: f64) -> String {
    let lang = match language {
        "fr" => Language::french(),
        "en" => Language::english(),
        "de" => Language::german(),
        "it" => Language::italian(),
        "es" => Language::spanish(),
        "nl" => Language::dutch(),
        "pt" => Language::Portuguese(Portuguese::default()),
        _ => Language::english(),
    };
    replace_numbers_in_text(text, &lang, threshold)
}

/// Add a space before ? and ! if they are preceded by a non-space character.
/// A run of marks stays together (Plumed): "Attention!!!" gives "Attention !!!", not "! ! !".
fn add_space_before_punctuation(text: &str) -> String {
    let mut result = String::with_capacity(text.len() + 10);
    let chars: Vec<char> = text.chars().collect();

    for (i, c) in chars.iter().enumerate() {
        if (*c == '?' || *c == '!') && i > 0 {
            let prev = chars[i - 1];
            // Only add space if previous character is not already a space or newline
            if !matches!(prev, ' ' | '\n' | '\t' | '?' | '!') {
                result.push(' ');
            }
        }
        result.push(*c);
    }

    result
}

/// Upper bound on cached patterns. Only reached after many rule edits (every
/// edited trigger adds a new pattern); the cache is then cleared and refilled.
const REGEX_CACHE_CAPACITY: usize = 4096;

/// Compiled patterns keyed by their source, so each rule is compiled once
/// instead of on every transcription. Invalid patterns are cached as `None`.
struct RegexCache {
    compiled: HashMap<String, Option<RuleRegex>>,
    capacity: usize,
}

impl RegexCache {
    fn new(capacity: usize) -> Self {
        Self {
            compiled: HashMap::new(),
            capacity,
        }
    }

    /// Regex clones are cheap (shared internals), so callers get their own handle.
    fn get_or_compile(&mut self, pattern: &str) -> Option<RuleRegex> {
        if let Some(compiled) = self.compiled.get(pattern) {
            return compiled.clone();
        }
        if self.compiled.len() >= self.capacity {
            self.compiled.clear();
        }
        let compiled = RuleRegex::new(pattern).ok();
        self.compiled.insert(pattern.to_string(), compiled.clone());
        compiled
    }
}

static REGEX_CACHE: LazyLock<Mutex<RegexCache>> =
    LazyLock::new(|| Mutex::new(RegexCache::new(REGEX_CACHE_CAPACITY)));

fn cached_regex(pattern: &str) -> Option<RuleRegex> {
    let mut cache = match REGEX_CACHE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    cache.get_or_compile(pattern)
}

/// Apply a custom rule based on the match mode
/// - Exact:  Simple string replace (e.g., "*" -> "")
/// - Smart:  Replace with surrounding punctuation handling (case-insensitive)
/// - Regex:  User-provided regex pattern with capture group support ($1, $2...)
pub(crate) fn apply_custom_rule(
    text: &str,
    trigger: &str,
    replacement: &str,
    match_mode: &MatchMode,
) -> String {
    match match_mode {
        MatchMode::Exact => text.replace(trigger, replacement),
        MatchMode::Smart => {
            let escaped_trigger = regex::escape(trigger);
            let pattern = format!(
                r"(?i)(?P<pre>(?:[,\.]\s|\s)?){start}{escaped}{end}[,\.]?",
                start = word_boundary_if(trigger.chars().next()),
                escaped = escaped_trigger,
                end = word_boundary_if(trigger.chars().last()),
            );
            match cached_regex(&pattern) {
                Some(re) if replacement.is_empty() => re.replace_all(text, "").into_owned(),
                Some(re) => {
                    let escaped = replacement.replace("$", "$$");
                    let replacement = format!("${{pre}}{}", escaped);
                    re.replace_all(text, &replacement).into_owned()
                }
                None => text.to_string(),
            }
        }
        MatchMode::Regex => match cached_regex(trigger) {
            Some(re) => re.replace_all(text, replacement).into_owned(),
            None => text.to_string(),
        },
    }
}

fn word_boundary_if(edge: Option<char>) -> &'static str {
    match edge {
        Some(c) if c.is_alphanumeric() || c == '_' => r"\b",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::BuiltInOptions;
    use super::*;

    /// Plumed defaults: French digits from 2 up ("un" stays a word, being
    /// also the article) and a space before ? and !.
    #[test]
    fn default_options_convert_french_numbers_from_two_and_space_punctuation() {
        let settings = FormattingSettings {
            built_in: BuiltInOptions::default(),
            rules: vec![],
        };
        let out = apply_formatting(
            "Il a un frère et deux soeurs, vingt-trois ans! Vraiment?".to_string(),
            &settings,
        );
        assert_eq!(out, "Il a un frère et 2 soeurs, 23 ans ! Vraiment ? ");
    }

    #[test]
    fn space_before_punctuation_keeps_a_run_of_marks_together() {
        assert_eq!(
            add_space_before_punctuation("Attention!!!"),
            "Attention !!!"
        );
        assert_eq!(add_space_before_punctuation("Quoi?!"), "Quoi ?!");
        assert_eq!(add_space_before_punctuation("Oui !"), "Oui !");
    }

    // Tests for apply_short_text_correction (pure transformation, no threshold guard)
    #[test]
    fn short_text_single_word_with_capital_and_period() {
        assert_eq!(apply_short_text_correction("Bonjour.".into()), "bonjour");
    }

    #[test]
    fn short_text_two_words() {
        assert_eq!(
            apply_short_text_correction("Très bien.".into()),
            "très bien"
        );
    }

    #[test]
    fn short_text_three_words() {
        assert_eq!(
            apply_short_text_correction("Un deux trois.".into()),
            "un deux trois"
        );
    }

    #[test]
    fn short_text_acronym_preserved() {
        assert_eq!(apply_short_text_correction("API.".into()), "API");
        assert_eq!(apply_short_text_correction("OK.".into()), "OK");
    }

    #[test]
    fn short_text_mixed_word_and_acronym() {
        assert_eq!(apply_short_text_correction("Mon API.".into()), "mon API");
    }

    #[test]
    fn short_text_keeps_inner_capitals() {
        assert_eq!(
            apply_short_text_correction("Syndrome de DiGeorge.".into()),
            "syndrome de DiGeorge"
        );
        assert_eq!(
            apply_short_text_correction("Prader-Willi.".into()),
            "Prader-Willi"
        );
    }

    #[test]
    fn short_text_already_lowercase() {
        assert_eq!(apply_short_text_correction("test.".into()), "test");
    }

    #[test]
    fn short_text_no_punctuation() {
        assert_eq!(apply_short_text_correction("Bonjour".into()), "bonjour");
    }

    #[test]
    fn short_text_word_with_apostrophe() {
        assert_eq!(
            apply_short_text_correction("Aujourd'hui.".into()),
            "aujourd'hui"
        );
    }

    #[test]
    fn short_text_mixed_case_preserved() {
        assert_eq!(apply_short_text_correction("iPhone.".into()), "iPhone");
    }

    #[test]
    fn short_text_exclamation_mark() {
        assert_eq!(apply_short_text_correction("Non!".into()), "non");
    }

    #[test]
    fn short_text_question_mark() {
        assert_eq!(apply_short_text_correction("Quoi?".into()), "quoi");
    }

    #[test]
    fn short_text_trailing_comma() {
        assert_eq!(apply_short_text_correction("Donc,".into()), "donc");
    }

    #[test]
    fn short_text_single_uppercase_letter() {
        assert_eq!(apply_short_text_correction("I.".into()), "I");
    }

    // Threshold tests via apply_formatting
    fn make_settings(threshold: usize) -> FormattingSettings {
        FormattingSettings {
            built_in: BuiltInOptions {
                short_text_correction: threshold,
                // isolate short text correction (the tests use number words)
                convert_text_numbers: false,
                ..Default::default()
            },
            rules: vec![],
        }
    }

    #[test]
    fn traced_formatting_records_each_step_in_order() {
        let mut trace = StepTrace::on();
        let result = apply_formatting_traced("Bonjour.".into(), &make_settings(1), &mut trace);
        let steps = trace.into_steps();
        let ids: Vec<PipelineStep> = steps.iter().map(|step| step.step_id).collect();
        assert_eq!(
            ids,
            vec![
                PipelineStep::ModelCorrections,
                PipelineStep::ShortText,
                PipelineStep::FormattingRules,
                PipelineStep::BuiltInFormatting,
            ]
        );
        assert_eq!(steps[0].text_after, "Bonjour.");
        assert_eq!(steps[1].text_after, "bonjour");
        assert_eq!(steps[3].text_after, result);
    }

    #[test]
    fn threshold_0_disables_correction() {
        let result = apply_formatting("Bonjour.".into(), &make_settings(0));
        assert!(result.contains("Bonjour."));
    }

    #[test]
    fn threshold_1_only_single_word() {
        assert_eq!(
            apply_formatting("Bonjour.".into(), &make_settings(1)).trim(),
            "bonjour"
        );
        assert!(apply_formatting("Très bien.".into(), &make_settings(1)).contains("Très bien."));
    }

    #[test]
    fn threshold_3_corrects_up_to_3_words() {
        assert_eq!(
            apply_formatting("Bonjour.".into(), &make_settings(3)).trim(),
            "bonjour"
        );
        assert_eq!(
            apply_formatting("Un deux trois.".into(), &make_settings(3)).trim(),
            "un deux trois"
        );
        assert!(
            apply_formatting("Un deux trois quatre.".into(), &make_settings(3))
                .contains("Un deux trois quatre.")
        );
    }

    #[test]
    fn threshold_5_corrects_up_to_5_words() {
        assert_eq!(
            apply_formatting("Un deux trois quatre cinq.".into(), &make_settings(5)).trim(),
            "un deux trois quatre cinq"
        );
        assert!(
            apply_formatting("Un deux trois quatre cinq six.".into(), &make_settings(5))
                .contains("Un deux trois quatre cinq six.")
        );
    }

    // Tests for Smart mode auto-spacing
    #[test]
    fn smart_mode_preserves_space_mid_sentence() {
        let result = apply_custom_rule("I'm gonna go", "gonna", "going to", &MatchMode::Smart);
        assert_eq!(result, "I'm going to go");
    }

    #[test]
    fn smart_mode_no_leading_space_at_start() {
        let result = apply_custom_rule("Gonna go now", "gonna", "going to", &MatchMode::Smart);
        assert_eq!(result, "going to go now");
    }

    #[test]
    fn smart_mode_preserves_punctuation_prefix() {
        let result = apply_custom_rule("hello, gonna go", "gonna", "going to", &MatchMode::Smart);
        assert_eq!(result, "hello, going to go");
    }

    #[test]
    fn smart_mode_leading_space_in_replacement_is_preserved() {
        let result = apply_custom_rule("I'm gonna go", "gonna", " going to", &MatchMode::Smart);
        assert_eq!(result, "I'm  going to go");
    }

    #[test]
    fn smart_mode_empty_replacement_deletes_with_space() {
        let result = apply_custom_rule("hello world foo", "world", "", &MatchMode::Smart);
        assert_eq!(result, "hello foo");
    }

    #[test]
    fn smart_mode_empty_replacement_at_start() {
        let result = apply_custom_rule("world foo", "world", "", &MatchMode::Smart);
        assert_eq!(result, " foo");
    }

    #[test]
    fn smart_mode_case_insensitive() {
        let result = apply_custom_rule("Hello WORLD test", "world", "earth", &MatchMode::Smart);
        assert_eq!(result, "Hello earth test");
    }

    #[test]
    fn regex_cache_compiles_pattern_once() {
        let mut cache = RegexCache::new(8);
        let first = cache.get_or_compile(r"a(\d)").unwrap();
        let second = cache.get_or_compile(r"a(\d)").unwrap();
        assert_eq!(cache.compiled.len(), 1);
        assert_eq!(first.as_str(), second.as_str());
    }

    #[test]
    fn regex_cache_stores_invalid_pattern_as_none() {
        let mut cache = RegexCache::new(8);
        assert!(cache.get_or_compile("(").is_none());
        assert!(cache.compiled.get("(").unwrap().is_none());
    }

    #[test]
    fn regex_cache_stays_bounded() {
        let mut cache = RegexCache::new(3);
        for i in 0..10 {
            cache.get_or_compile(&format!("p{i}"));
        }
        assert!(cache.compiled.len() <= 3);
        assert!(cache.get_or_compile("p0").is_some());
    }

    #[test]
    fn regex_mode_gives_same_result_on_repeated_calls() {
        for _ in 0..2 {
            assert_eq!(
                apply_custom_rule("item 42", r"item (\d+)", "#$1", &MatchMode::Regex),
                "#42"
            );
        }
    }

    #[test]
    fn regex_mode_accepts_lookbehind() {
        assert_eq!(
            apply_custom_rule(
                "plan de points 1, pas de points",
                r"(?<!pas )de points",
                ":",
                &MatchMode::Regex
            ),
            "plan : 1, pas de points"
        );
    }

    #[test]
    fn regex_mode_invalid_pattern_leaves_text_unchanged() {
        for _ in 0..2 {
            assert_eq!(
                apply_custom_rule("hello", "(", "x", &MatchMode::Regex),
                "hello"
            );
        }
    }

    #[test]
    fn smart_mode_strips_trailing_punctuation() {
        let result = apply_custom_rule("hello world.", "world", "earth", &MatchMode::Smart);
        assert_eq!(result, "hello earth");
    }

    #[test]
    fn medical_fixes_toggle() {
        let text = "Sous tacadol le soir.";
        let mut settings = make_settings(0);
        settings.built_in.trailing_space = false;
        assert_eq!(
            apply_formatting(text.to_string(), &settings),
            "Sous Takadol le soir."
        );
        settings.built_in.medical_fixes = false;
        assert_eq!(apply_formatting(text.to_string(), &settings), text);
    }

    #[test]
    fn should_keep_longer_words_when_smart_trigger_is_inside_them() {
        let result = apply_custom_rule(
            "The story of the repository history",
            "tory",
            "tauri",
            &MatchMode::Smart,
        );
        assert_eq!(result, "The story of the repository history");
    }

    #[test]
    fn should_replace_the_whole_word_when_smart_trigger_matches_it() {
        let result = apply_custom_rule("I use tory, daily", "tory", "tauri", &MatchMode::Smart);
        assert_eq!(result, "I use tauri daily");
    }

    #[test]
    fn should_match_anywhere_when_smart_trigger_edges_are_symbols() {
        let result = apply_custom_rule("a**b", "**", "", &MatchMode::Smart);
        assert_eq!(result, "ab");
    }

    #[test]
    fn should_convert_number_words_to_digits_when_language_is_portuguese() {
        assert_eq!(convert_text_numbers("vinte e um", "pt", 0.0), "21");
    }
}
