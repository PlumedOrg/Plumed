//! UltiMed's French medical dictation rules (units, vital signs, dictated
//! punctuation and layout), seeded as the user's formatting rules on a fresh
//! install. Unlike the drug fixes they are ordinary user rules from then on:
//! the user edits, disables or deletes them in the formatting rules UI.
//!
//! The bundled file is `rules/dictation_rules.csv` of the rules repo, copied
//! as is by `medical-data/sync-regex-fixes.sh` (see `medical-data/SOURCE.md`),
//! and read here, as is a newer one downloaded from the `dictation-rules`
//! release. Written with Claude Code.
//!
//! CSV format: columns `id,remplacement,regex,example_pre,example_post`,
//! optional `name` (display label, empty for most rules) and
//! `after_number_conversion` (`true` skips the ordinary pass and runs the rule
//! only after number conversion), blank lines and `#` comment lines ignored,
//! `\n` in a replacement or an example is a newline. Rows whose replacement
//! ends in `\u` (uppercase the next letter)
//! are skipped: Plumed's formatter cannot do that. Lookarounds are fine, the
//! formatter falls back to `fancy_regex` for them (`RuleRegex`).

use crate::formatting_rules::types::{FormattingRule, MatchMode};
use log::warn;

/// The bundled CSV, used unless a newer `dictation-rules` set is downloaded
/// (see `data_set::DictationData`).
pub(crate) const BUNDLED_CSV: &str =
    include_str!("../../medical-data/regex-fixes/dictation_rules.csv");

/// Hashed into every rule id, with the rule's examples. The value comes from
/// the murmure-regex converter these rules used to go through: keeping it
/// keeps the ids, and so the user's edits and the telemetry baseline, stable.
const ID_SOURCE_NAME: &str = "regex.csv";

/// Ends a replacement that uppercases the letter after the match.
const UPPERCASE_MARKER: &str = "\\u";

#[derive(Debug, PartialEq)]
struct DictationRule {
    id: String,
    trigger: String,
    replacement: String,
    example_pre: String,
    example_post: String,
    name: Option<String>,
    after_number_conversion: bool,
}

/// Splits CSV `text` into records of fields (RFC 4180: a field in double
/// quotes may hold commas, newlines and `""` for a quote). Example:
/// `a,"b,""c""\nd"` gives `[["a", "b,\"c\"\nd"]]`.
fn parse_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (in_quotes, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => in_quotes = false,
            (true, _) => field.push(c),
            (false, '"') => in_quotes = true,
            (false, ',') => record.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            (false, _) => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

/// The rules of the CSV `text`, skipped rows left out.
fn parse(text: &str) -> Vec<DictationRule> {
    // Blank and comment lines go before the CSV parsing, as in the rules
    // repo's own test, so they are dropped even inside a quoted field.
    let kept: String = text
        .split_inclusive('\n')
        .filter(|line| !line.trim().is_empty() && !line.trim().starts_with('#'))
        .collect();
    let mut records = parse_records(&kept).into_iter();
    let Some(header) = records.next() else {
        return Vec::new();
    };
    let column = |name: &str| header.iter().position(|h| h == name);
    let (Some(replacement_at), Some(trigger_at), Some(pre_at), Some(post_at)) = (
        column("remplacement"),
        column("regex"),
        column("example_pre"),
        column("example_post"),
    ) else {
        warn!("Dictation rules: unexpected CSV header {header:?}");
        return Vec::new();
    };
    let name_at = column("name");
    let after_number_conversion_at = column("after_number_conversion");
    let newlines = |s: &str| s.replace("\\n", "\n");
    records
        .filter_map(|record| {
            let field = |at: usize| record.get(at).map(String::as_str).unwrap_or_default();
            let (trigger, replacement) = (field(trigger_at), field(replacement_at));
            // A replacement of spaces only is a real rule (an indent).
            if trigger.trim().is_empty() || replacement.is_empty() {
                return None;
            }
            if replacement.ends_with(UPPERCASE_MARKER) {
                return None;
            }
            let (example_pre, example_post) = (newlines(field(pre_at)), newlines(field(post_at)));
            let id_source = format!("{ID_SOURCE_NAME}\0{example_pre}\0{example_post}");
            let name = name_at.map(field).map(str::trim).filter(|n| !n.is_empty());
            let after_number_conversion = after_number_conversion_at
                .map(field)
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"));
            Some(DictationRule {
                id: uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, id_source.as_bytes())
                    .to_string(),
                trigger: trigger.to_string(),
                replacement: newlines(replacement),
                example_pre,
                example_post,
                name: name.map(str::to_string),
                after_number_conversion,
            })
        })
        .collect()
}

/// The formatting rules of the CSV `text`.
pub(crate) fn rules_of(text: &str) -> Vec<FormattingRule> {
    parse(text)
        .into_iter()
        .map(|rule| FormattingRule {
            id: rule.id,
            trigger: rule.trigger,
            replacement: rule.replacement,
            enabled: true,
            match_mode: MatchMode::Regex,
            name: rule.name,
            after_number_conversion: rule.after_number_conversion,
        })
        .collect()
}

/// The dictation rules in use (downloaded or bundled): those of a fresh
/// install, and those the untouched seeded rules follow.
pub fn default_rules() -> Vec<FormattingRule> {
    rules_of(&super::data_set::active::<super::data_set::DictationData>().csv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatting_rules::paragraph_capitals::capitalize_new_paragraphs;
    use crate::formatting_rules::types::BuiltInOptions;
    use crate::formatting_rules::{apply_formatting, FormattingSettings};

    fn bundled() -> Vec<DictationRule> {
        parse(BUNDLED_CSV)
    }

    /// Only the given user rules, every built-in option off.
    fn rules_only(rules: Vec<FormattingRule>) -> FormattingSettings {
        FormattingSettings {
            built_in: BuiltInOptions {
                short_text_correction: 0,
                trailing_space: false,
                medical_fixes: false,
                space_before_punctuation: false,
                convert_text_numbers: false,
                ..BuiltInOptions::default()
            },
            rules,
        }
    }

    #[test]
    fn fresh_install_gets_the_dictation_rules() {
        let rules = FormattingSettings::default().rules;
        assert_eq!(rules.len(), bundled().len());
        assert!(rules.len() > 40);
        assert!(rules
            .iter()
            .all(|r| r.enabled && r.match_mode == MatchMode::Regex));
    }

    /// The ids must not change: user edits and the telemetry baseline refer
    /// to them. These two were computed by the murmure-regex converter.
    #[test]
    fn rule_ids_stay_those_of_the_converter() {
        let rules = bundled();
        let id_of = |pre: &str| {
            rules
                .iter()
                .find(|r| r.example_pre == pre)
                .map(|r| r.id.as_str())
        };
        assert_eq!(
            id_of("15 mg par kilo par jour"),
            Some("82534e5d-07f6-5171-a4ed-994ed28527f7")
        );
        // `\n` in the CSV example: the id hashes the real newline.
        let newline = rules
            .iter()
            .find(|r| r.example_pre == " à la ligne ")
            .unwrap();
        assert_eq!(newline.id, "045c3d1c-f058-52f1-8e67-9eb07423b36a");
        assert_eq!(newline.replacement, "\n");
    }

    #[test]
    fn unsupported_and_empty_rows_are_skipped() {
        let csv = "id,remplacement,regex,example_pre,example_post\n\
                   # === section ===\n\
                   \n\
                   a,\"    $1\\u\",\"(?i)alinea\",x,y\n\
                   b,X,\"(?<=a)b\",ab,aX\n\
                   c,,word,w,w\n\
                   d,\" \",\"\\s+\",\"a  b\",\"a b\"\n\
                   e,\"x, \"\"y\"\"\\nz\",q,q,\"x, \"\"y\"\"\\nz\"\n";
        let rules = parse(csv);
        let triggers: Vec<&str> = rules.iter().map(|r| r.trigger.as_str()).collect();
        // The lookbehind row is kept: the formatter runs it with fancy_regex.
        assert_eq!(triggers, ["(?<=a)b", "\\s+", "q"]);
        assert_eq!(rules[2].replacement, "x, \"y\"\nz");
    }

    #[test]
    fn the_optional_name_column_labels_rules() {
        let csv = "id,remplacement,regex,example_pre,example_post,name\n\
                   a,X,x,x,X,\" Mon nom \"\n\
                   b,Y,y,y,Y,\n\
                   c,Z,z,z,Z\n";
        let names: Vec<Option<String>> = rules_of(csv).into_iter().map(|r| r.name).collect();
        assert_eq!(names, [Some("Mon nom".to_string()), None, None]);
        // Without the column (older sets), no names.
        assert!(
            rules_of("id,remplacement,regex,example_pre,example_post\na,X,x,x,X\n")[0]
                .name
                .is_none()
        );
    }

    #[test]
    fn the_optional_after_number_conversion_column_marks_rules() {
        let csv = "id,remplacement,regex,example_pre,example_post,name,after_number_conversion\n\
                   a,X,x,x,X,,true\n\
                   b,Y,y,y,Y,,false\n\
                   c,Z,z,z,Z\n";
        let flags: Vec<bool> = rules_of(csv)
            .into_iter()
            .map(|rule| rule.after_number_conversion)
            .collect();
        assert_eq!(flags, [true, false, false]);
        // Without the column (older sets), every rule stays ordinary.
        assert!(
            !rules_of("id,remplacement,regex,example_pre,example_post\na,X,x,x,X\n")[0]
                .after_number_conversion
        );
    }

    /// Rules writing a temporary form that a later rule undoes on purpose, so
    /// their own example never survives the whole list: "à la ligne de base"
    /// becomes "à la-ligne de base" to hide it from the line break rule, then
    /// goes back. Same exemption as the rules repo's `TEMPORARY_FORM_RULES`.
    const TEMPORARY_FORM_RULES: &[&str] = &[
        // 7b0cbb3c-9ef7 in the rules repo, converted like every id.
        "2224f6ea-d4e4-5e47-95b2-5fb1e196ffd5",
        // 3a464cb9-02b5: "9 h 5" -> "9h 05", glued to "9h05" by the next rule.
        "4cb3fb20-130c-5b7f-8329-e79ca54c6832",
        // a94ff9da-b203, 8f2ff7a5-bdb4, 1e2aa3ae-0cff: "1h et demie" -> "1h 30",
        // "2 h et quart" -> "2h 15", "8h pile" -> "8h 00", glued the same way.
        "d1cd4670-30c4-5e21-a216-e1ce13f173e5",
        "88b18a2d-f0b9-5b6e-9087-5af5bd78a231",
        "05244cd5-e557-5a03-86e6-0e3f5c03e470",
    ];

    /// The text Plumed should write for an example: the rules repo checks its
    /// examples without the app's paragraph capitals step
    /// (`formatting_rules::paragraph_capitals`), so it is applied here.
    fn expected(source: &DictationRule) -> String {
        capitalize_new_paragraphs(&source.example_post)
    }

    /// Every example whose output differs from the expected text, when run
    /// through the settings that `settings_for` builds from the example's rule.
    /// Rules whose id is in `skip` are not checked.
    fn mismatches(
        settings_for: impl Fn(FormattingRule) -> FormattingSettings,
        skip: &[&str],
    ) -> String {
        rules_of(BUNDLED_CSV)
            .into_iter()
            .zip(bundled())
            .filter(|(_, source)| !skip.contains(&source.id.as_str()))
            .filter_map(|(rule, source)| {
                let got = apply_formatting(source.example_pre.clone(), &settings_for(rule));
                let want = expected(&source);
                (got != want).then(|| {
                    format!(
                        "{}: {:?} -> {got:?}, expected {want:?}",
                        source.id, source.example_pre
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Each rule alone turns its example into the expected text, with
    /// Plumed's regex engine (the rules repo checks them with Python's `re`).
    #[test]
    fn each_rule_fixes_its_example() {
        let failures = mismatches(|rule| rules_only(vec![rule]), &[]);
        assert!(failures.is_empty(), "{failures}");
    }

    /// All rules together still give each example's expected text: no rule
    /// undoes another one's work.
    #[test]
    fn rules_do_not_interfere() {
        let all = rules_only(rules_of(BUNDLED_CSV));
        let failures = mismatches(|_| all.clone(), TEMPORARY_FORM_RULES);
        assert!(failures.is_empty(), "{failures}");
    }

    /// With the default options (numbers converted from 2 up, "un" kept as
    /// a word since it is also an article), the bundled rules still write a
    /// dose of one as a digit, and leave surgical "points" alone.
    #[test]
    fn default_settings_write_one_unit_as_a_digit() {
        let out = |text: &str| apply_formatting(text.to_string(), &FormattingSettings::default());
        assert_eq!(out("un gramme de paracétamol"), "1 g de paracétamol ");
        assert_eq!(out("un frère et deux milligrammes"), "un frère et 2 mg ");
        assert_eq!(
            out("on pose trois points de suture"),
            "on pose 3 points de suture "
        );
    }

    #[test]
    fn default_settings_write_numeric_ranges_with_one_as_a_digit() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        for (pre, post) in [
            ("un à 2", "1 à 2"),
            ("un à 10", "1 à 10"),
            ("un à deux", "1 à 2"),
            ("un à vingt-trois", "1 à 23"),
            ("Un à 2,5", "1 à 2,5"),
            ("1 à 2", "1 à 2"),
            ("une à 2", "une à 2"),
        ] {
            assert_eq!(out(pre), post, "input: {pre}");
        }
        assert_eq!(out("un frère et deux milligrammes"), "un frère et 2 mg");
    }

    #[test]
    fn numeric_range_rule_runs_after_the_formatting_rules_step() {
        let settings = FormattingSettings::default();
        for (pre, post) in [
            ("un à 2", "1 à 2"),
            ("un à 10", "1 à 10"),
            ("un à deux", "1 à 2"),
        ] {
            let mut trace = crate::history::StepTrace::on();
            let result = crate::formatting_rules::apply_formatting_traced(
                pre.to_string(),
                &settings,
                &mut trace,
            );
            let steps = trace.into_steps();
            let formatting = steps
                .iter()
                .find(|step| step.step_id == crate::history::PipelineStep::FormattingRules)
                .unwrap();
            assert_eq!(formatting.text_after, pre, "input: {pre}");
            assert_eq!(result, post, "input: {pre}");
        }
    }

    #[test]
    fn numeric_range_rule_still_waits_for_digits_when_conversion_is_disabled() {
        let rule = rules_of(BUNDLED_CSV)
            .into_iter()
            .find(|rule| rule.trigger == r"\b[Uu]n(\s+à\s+\d)")
            .unwrap();
        assert!(rule.after_number_conversion);
        let settings = rules_only(vec![rule]);
        let out = |text: &str| apply_formatting(text.to_string(), &settings);
        // The post-conversion phase runs even when conversion is a no-op.
        assert_eq!(out("un à 2"), "1 à 2");
        assert_eq!(out("un à 10"), "1 à 10");
        for kept in [
            "un à deux",
            "un à cinq",
            "1 à 2",
            "un frère",
            "une à 2",
            "un à la ligne",
        ] {
            assert_eq!(out(kept), kept);
        }
    }

    #[test]
    fn default_settings_shorten_doses_spelled_out_by_the_model() {
        let out = |text: &str| apply_formatting(text.to_string(), &FormattingSettings::default());
        assert_eq!(
            out("Amoxicilline quinze milligrammes par kilo par jour."),
            "Amoxicilline 15 mg/kg/j. "
        );
    }

    #[test]
    fn default_settings_shorten_vital_signs_spelled_out_by_the_model() {
        // trimmed: short dictations get no trailing space
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("pouls soixante-quinze régulier"), "FC 75 bpm régulier");
        assert_eq!(out("saturation quatre-vingt-dix-huit"), "SpO2 98%");
        assert_eq!(out("tension cent vingt quatre-vingts"), "TA : 120/80");
        assert_eq!(out("tension cent trente quatre vingt"), "TA : 130/80");
        assert_eq!(out("température trente-huit virgule deux"), "T° 38,2");
        assert_eq!(out("pouls un peu filant"), "pouls un peu filant");
    }

    #[test]
    fn default_settings_handle_misheard_dashes_quotes_and_exclamations() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("post très union opératoire"), "post-opératoire");
        assert_eq!(
            out("Il dit ouvrez les guillemets j'ai mal ferré les guillemets depuis hier"),
            "Il dit \"j'ai mal\" depuis hier"
        );
        assert_eq!(out("Attention trois points d'exclamation"), "Attention !!!");
        // The colon rule must not eat "deux" of "deux points d'exclamation".
        assert!(!out("Attention deux points d'exclamation").contains(':'));
    }

    #[test]
    fn default_settings_handle_misheard_dash_pouls_parenthesis_and_line() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("Nouveau tirai paracétamol"), "- paracétamol");
        assert_eq!(out("Au repos pou soixante-quinze"), "Au repos FC 75 bpm");
        assert_eq!(out("Au repos poux 80"), "Au repos FC 80 bpm");
        assert!(out("Ouvait la parenthèse").starts_with('('));
        assert_eq!(out("a sous du ligne b"), "a\nb");
    }

    #[test]
    fn default_settings_shorten_hours_per_night_day_and_week() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("dort une heure par nuit"), "dort 1h/nuit");
        assert_eq!(out("dort deux heures par jour"), "dort 2h/j");
        assert_eq!(out("sport trois heures par semaine"), "sport 3h/sem");
        assert_eq!(out("se lève 3 fois par nuit"), "se lève 3/nuit");
        assert_eq!(out("se lève trois fois par nuit"), "se lève 3/nuit");
        assert_eq!(out("se lève une fois par nuit"), "se lève 1/nuit");
        assert_eq!(out("prend une fois par jour"), "prend 1/j");
        assert_eq!(
            out("on se voit tout à l'heure"),
            "on se voit tout à l'heure"
        );
    }

    #[test]
    fn default_settings_write_half_quarter_and_exact_hours() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("arrivé à 1h et demie"), "arrivé à 1h30");
        assert_eq!(out("arrivé à deux heures et demie"), "arrivé à 2h30");
        assert_eq!(out("revu à 14 h et quart"), "revu à 14h15");
        assert_eq!(out("revu à dix-sept heures et quart"), "revu à 17h15");
        assert_eq!(out("rendez-vous à 8 h pile"), "rendez-vous à 8h00");
        assert_eq!(out("rendez-vous à huit heures pille"), "rendez-vous à 8h00");
        assert_eq!(out("une pile de dossiers"), "une pile de dossiers");
    }

    #[test]
    fn default_settings_merge_a_colon_next_to_deux_points() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(
            out("Traitement : deux points paracétamol"),
            "Traitement : paracétamol"
        );
    }

    /// "de points" misheard for "deux points" (UltiMed v1/v2) is a lookahead
    /// rule, so this also checks the fancy_regex fallback end to end.
    #[test]
    fn default_settings_turn_a_misheard_de_points_into_a_colon() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("Conclusion de points RAS"), "Conclusion : RAS");
        assert_eq!(
            out("Au total de points une pneumopathie"),
            "Au total : une pneumopathie"
        );
        for kept in [
            "pas de point d'appel infectieux",
            "pas de points de suture",
            "un nuage de points",
            "son total de points à 24",
            "stéréogramme de points aléatoires",
            "Fermeture par de points séparés",
        ] {
            assert_eq!(out(kept), kept);
        }
    }

    #[test]
    fn default_settings_keep_the_noun_point() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim()
                .to_string()
        };
        assert!(out("Apyrétique point le patient va bien").starts_with("Apyrétique."));
        for kept in [
            "pas de point d'appel infectieux",
            "mise au point du traitement",
            "point de côté droit",
            "à quel point il souffre",
            "un point noir",
            "faire le point",
            "On va faire le point avec la famille",
            "faire un point",
            "faire des points",
            "faire les points",
            "Nous avons fait le point.",
            "faire le point sur le traitement",
            "faire un nouveau point",
            "faire un autre point",
            "un rapide point",
            "un bref point",
            "le second point",
        ] {
            assert_eq!(out(kept), kept);
        }
    }

    #[test]
    fn default_settings_open_a_capitalized_paragraph() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim()
                .to_string()
        };
        assert_eq!(
            out("fin de l'examen paragraphe suivant conclusion favorable"),
            "fin de l'examen.\n\nConclusion favorable"
        );
        // said as plain words after a determiner
        assert_eq!(
            out("voir le paragraphe suivant"),
            "voir le paragraphe suivant"
        );
        // a plain line break keeps the case
        assert_eq!(out("a saut de ligne b"), "a\n\nb");
    }

    #[test]
    fn default_settings_capitalize_care_acronyms() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim()
                .to_string()
        };
        assert_eq!(out("patient en hav"), "patient en HAV");
        assert_eq!(out("admis en Spdt"), "admis en SPDT");
        assert_eq!(out("admis en s.p.p.i"), "admis en SPPI");
        assert_eq!(out("mesure de SPD RE"), "mesure de SPDRE");
        assert_eq!(out("levée de la sdre"), "levée de la SDRE");
        assert_eq!(out("il vit au Havre"), "il vit au Havre");
    }

    #[test]
    fn default_settings_write_scores_and_days_compactly() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("EVA cinq sur dix"), "EVA 5/10");
        assert_eq!(out("MMSE vingt-cinq sur trente"), "MMSE 25/30");
        assert_eq!(out("Glasgow 15 sur 15"), "Glasgow 15/15");
        assert_eq!(out("pose deux sur la table"), "pose 2 sur la table");
        assert_eq!(out("ablation des fils à J 10"), "ablation des fils à J10");
        assert_eq!(out("revu à J 0 et J 7"), "revu à J0 et J7");
        // Number words become digits after the rules: the digit rules rerun.
        assert_eq!(out("revu à J cinq"), "revu à J5");
        assert_eq!(
            out("ablation des fils à J quinze"),
            "ablation des fils à J15"
        );
    }

    #[test]
    fn default_settings_handle_par_mois_dit_auto_and_kept_line_names() {
        let out = |text: &str| {
            apply_formatting(text.to_string(), &FormattingSettings::default())
                .trim_end()
                .to_string()
        };
        assert_eq!(out("crises 3 par mois"), "crises 3/mois");
        assert_eq!(out("crises trois par mois"), "crises 3/mois");
        assert_eq!(out("le premier par mois"), "le premier par mois");
        assert_eq!(out("Di venir de Paris"), "Dit venir de Paris");
        // The medical fixes write "DiGeorge" in one word before these rules.
        assert_eq!(out("syndrome de DiGeorge"), "syndrome de DiGeorge");
        assert_eq!(
            out("auto- ou hétéroagressivité"),
            "auto ou hétéroagressivité"
        );
        assert_eq!(out("auto-agressif"), "auto-agressif");
        assert_eq!(
            out("retour à la ligne de base"),
            "retour à la ligne de base"
        );
        assert_eq!(
            out("sus-décalage par rapport à la ligne isoélectrique"),
            "sus-décalage par rapport à la ligne isoélectrique"
        );
        assert_eq!(out("texte à la ligne suite"), "texte\nsuite");
    }

    /// Rules able to match a digit run again after the number conversion
    /// (`formatting_rules::digit_rules`), so a rule must leave its own output
    /// alone: each rule applied to its expected text changes nothing.
    #[test]
    fn each_rule_leaves_its_output_alone() {
        let failures = rules_of(BUNDLED_CSV)
            .into_iter()
            .zip(bundled())
            .filter_map(|(rule, source)| {
                let want = expected(&source);
                let got = apply_formatting(want.clone(), &rules_only(vec![rule]));
                (got != want).then(|| format!("{}: {want:?} -> {got:?}", source.id))
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(failures.is_empty(), "{failures}");
    }
}
