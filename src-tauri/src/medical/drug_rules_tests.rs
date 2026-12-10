use super::*;

const W: &str = r"[0-9A-Za-z_\u00C0-\u00D6\u00D8-\u00F6\u00F8-\u024F";

/// A rule in the exact shape the compiler emits, optionally excluded after titles.
fn pattern(core: &str, titles: &[&str]) -> String {
    let exclusions: String = titles
        .iter()
        .map(|t| format!("(?<!(?<!{W}]){t})"))
        .collect();
    format!(
        "{exclusions}(?<!{W}-])(?:(?<!['’])|(?<=(?<!{W}])[dlnjmtsc]['’])|(?<=qu['’])){core}(?!{W}-])"
    )
}

fn rules(list: &[(String, &str, &[&str])], always: &[u32]) -> DrugRules {
    // A rule without anchor words gets a variant that cannot be anchored.
    let jsonl: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(i, (pattern, replacement, words))| {
            let variants: Vec<String> = if always.contains(&(i as u32)) {
                vec!["l'a.b".to_string()]
            } else {
                words.iter().map(|w| w.to_string()).collect()
            };
            serde_json::json!({"pattern": pattern, "replacement": replacement, "variants": variants})
                .to_string()
        })
        .collect();
    DrugRules::new(Arc::new(Bundled::from_jsonl(&[&jsonl.join("\n")])), &[])
}

fn bundled() -> DrugRules {
    DrugRules::new(crate::medical::data_set::current().rules.clone(), &[])
}

#[test]
fn replaces_on_word_boundaries_only() {
    let r = rules(
        &[(
            pattern("m[iy]rtazapine", &[]),
            "mirtazapine",
            &["myrtazapine"],
        )],
        &[],
    );
    assert_eq!(r.apply("sous myrtazapine."), "sous mirtazapine.");
    assert_eq!(r.apply("sous xmyrtazapine"), "sous xmyrtazapine");
    assert_eq!(r.apply("sous myrtazapines"), "sous myrtazapines");
    assert_eq!(r.apply("sous -myrtazapine"), "sous -myrtazapine");
    assert_eq!(r.apply("sous myrtazapine-x"), "sous myrtazapine-x");
}

#[test]
fn keeps_leading_capital_and_matches_case_insensitively() {
    let r = rules(
        &[(
            pattern("m[iy]rtazapine", &[]),
            "mirtazapine",
            &["myrtazapine"],
        )],
        &[],
    );
    assert_eq!(r.apply("Myrtazapine le soir"), "Mirtazapine le soir");
    assert_eq!(r.apply("MYRTAZAPINE"), "Mirtazapine");
}

#[test]
fn elided_articles_are_allowed_other_apostrophes_are_not() {
    let r = rules(&[(pattern("[eé]sope", &[]), "Ésope", &["esope"])], &[]);
    assert_eq!(r.apply("l'esope"), "l'Ésope");
    assert_eq!(r.apply("qu’esope"), "qu’Ésope");
    assert_eq!(r.apply("aujourd'esope"), "aujourd'esope");
    // "x" before the elided "l" is a word char: not an article.
    assert_eq!(r.apply("xl'esope"), "xl'esope");
}

/// A `"no_elision": true` rule: its replacement starts with an article.
#[test]
fn no_elision_rules_never_fire_after_an_apostrophe() {
    let p = format!("(?<!{W}-])(?<!['’])all[eè]ve(?!{W}-])");
    let r = rules(&[(p, "la lèvre", &["allève"])], &[]);
    assert_eq!(r.apply("l'allève"), "l'allève");
    assert_eq!(r.apply("L’allève"), "L’allève");
    assert_eq!(r.apply("qu'allève"), "qu'allève");
    assert_eq!(r.apply("une allève"), "une la lèvre");
    assert_eq!(r.apply("allève"), "la lèvre");
}

/// UltiMed rules 2026.12.10.1: "l'asperlatine" used to become
/// "l'la scarlatine" and "d'audiurétiques" "d'aux diurétiques".
#[test]
fn bundled_rules_do_not_double_articles() {
    let r = bundled();
    for (heard, want) in [
        ("l'asperlatine", "l'asperlatine"),
        ("une asperlatine", "une la scarlatine"),
        ("d'audiurétiques", "d'audiurétiques"),
        ("L’audiurétiques", "L’audiurétiques"),
        (
            "Prescription devant la faxine.",
            "Prescription de venlafaxine.",
        ),
    ] {
        assert_eq!(r.apply(heard), want, "input: {heard}");
    }
}

#[test]
fn title_exclusions_block_only_right_after_the_title() {
    let titles: &[&str] = &["docteur ", r"dr\. "];
    let r = rules(&[(pattern("solian", titles), "Solian", &["solian"])], &[]);
    assert_eq!(
        r.apply("vu par le docteur solian"),
        "vu par le docteur solian"
    );
    assert_eq!(r.apply("vu par le Dr. solian"), "vu par le Dr. solian");
    assert_eq!(r.apply("sous solian"), "sous Solian");
    assert_eq!(r.apply("xdocteur solian"), "xdocteur Solian");
}

#[test]
fn later_rules_see_earlier_rewrites_but_earlier_ones_do_not_rerun() {
    let r = rules(
        &[
            (pattern("aa", &[]), "bb", &["aa"]),
            (pattern("bb", &[]), "cc", &["bb"]),
            (pattern("cc", &[]), "aa", &["cc"]),
        ],
        &[],
    );
    assert_eq!(r.apply("aa"), r.apply_naive("aa"));
    assert_eq!(r.apply("aa"), "aa");
    assert_eq!(r.apply("bb"), "aa");
}

#[test]
fn always_rules_run_without_anchor() {
    let r = rules(
        &[(
            pattern(r"l['’]ananas[\s-]+de[\s-]+l['’]umab", &[]),
            "lanadelumab",
            &[],
        )],
        &[0],
    );
    assert_eq!(r.apply("sous l'ananas de l'umab"), "sous lanadelumab");
}

#[test]
fn unsafe_or_malformed_rules_are_skipped() {
    let r = rules(
        &[
            (pattern("abc", &[]), "a\u{202e}b", &["abc"]),
            ("(?<=x)abc".to_string(), "def", &["abc"]),
            (pattern("abc", &[]), "ok", &["abc"]),
        ],
        &[],
    );
    assert_eq!(r.apply("abc"), "ok");
}

#[test]
fn fold_strips_accents_and_lowercases() {
    assert_eq!(fold("Médicament ÉTÉ"), "medicament ete");
}

fn mirtazapine_base() -> Arc<Bundled> {
    let rule = serde_json::json!({
        "pattern": pattern("m[iy]rtazapine", &["docteur "]),
        "replacement": "mirtazapine",
        "variants": ["myrtazapine"],
    });
    Arc::new(Bundled::from_jsonl(&[&rule.to_string()]))
}

fn edit(original: Option<String>, core: &str, replacement: &str, enabled: bool) -> RuleEdit {
    RuleEdit {
        original,
        core: core.to_string(),
        replacement: replacement.to_string(),
        enabled,
    }
}

#[test]
fn edits_disable_change_and_add_rules() {
    let base = mirtazapine_base();
    let original = Some(pattern("m[iy]rtazapine", &["docteur "]));

    let disabled = DrugRules::new(
        base.clone(),
        &[edit(original.clone(), "m[iy]rtazapine", "x", false)],
    );
    assert_eq!(disabled.apply("sous myrtazapine"), "sous myrtazapine");

    let renamed = DrugRules::new(
        base.clone(),
        &[edit(original.clone(), "m[iy]rtazapine", "Norset", true)],
    );
    assert_eq!(renamed.apply("sous myrtazapine"), "sous Norset");

    // A new core is no longer under the bundled anchor, yet it runs, and
    // keeps the bundled rule's title exclusions.
    let new_core = DrugRules::new(
        base.clone(),
        &[edit(original, "mirta", "mirtazapine", true)],
    );
    assert_eq!(new_core.apply("sous mirta"), "sous mirtazapine");
    assert_eq!(new_core.apply("docteur mirta"), "docteur mirta");

    // Added rules run before the bundled ones, on word boundaries.
    let added = DrugRules::new(base, &[edit(None, "dupont", "Dupond", true)]);
    assert_eq!(
        added.apply("Dupont sous myrtazapine"),
        "Dupond sous mirtazapine"
    );
    assert_eq!(added.apply("dupontel"), "dupontel");
    assert_eq!(added.apply("Dupont"), added.apply_naive("Dupont"));
}

#[test]
fn invalid_or_stale_edits_are_ignored() {
    let base = mirtazapine_base();
    let edits = [
        edit(
            Some(pattern("m[iy]rtazapine", &["docteur "])),
            "(",
            "x",
            true,
        ),
        edit(Some("no longer bundled".to_string()), "a", "b", true),
        edit(None, "(?<=a)b", "c", true),
    ];
    let rules = DrugRules::new(base, &edits);
    assert_eq!(rules.apply("sous myrtazapine ab"), "sous mirtazapine ab");
    assert!(validate_edit(&edits[0]).is_err());
    assert!(validate_edit(&edits[2]).is_err());
    assert!(validate_edit(&edit(None, "a", "\u{1b}[31m", true)).is_err());
}

#[test]
fn search_finds_rules_by_right_or_misheard_word() {
    let base = mirtazapine_base();
    assert_eq!(base.search("Mirtazapine", 10).len(), 1);
    assert_eq!(base.search("sous myrtazapine", 10).len(), 1);
    assert!(base.search("paracetamol", 10).is_empty());
    assert!(base.search("  ", 10).is_empty());
}

/// Outputs of ParakeetWeb's `applyDrugRules` (JavaScript) on real
/// transcriptions, with the bundled rules.
#[test]
fn bundled_rules_match_parakeetweb() {
    let r = bundled();
    let cases = [
        ("Prescription de tacadol 100 milligrammes en comprimé, une prise matin et soir.", "Prescription de Takadol 100 milligrammes en comprimé, une prise matin et soir."),
        ("Renouvellement du fascigine 500 milligrammes, 1 comprimé matin et soir pendant 5 jours.", "Renouvellement du Fasigyne 500 milligrammes, 1 comprimé matin et soir pendant 5 jours."),
        ("Le patient décrit une polllachiurie diurne et une dysurie intermittente.", "Le patient décrit une pollakiurie diurne et une dysurie intermittente."),
        ("Le muscle soucrural est souvent négligé dans les douleurs antérieures du genou.", "Le muscle sous-crural est souvent négligé dans les douleurs antérieures du genou."),
        ("L'envahissement du muscle d'arthos est exclu par la biopsie profonde.", "L'envahissement du muscle dartos est exclu par la biopsie profonde."),
        ("La patiente se plaint de picotements persistants malgré le cellulisque.", "La patiente se plaint de picotements persistants malgré le Celluvisc."),
        ("Traitement par humuline rapide avant les repas, et lampus le soir au coucher.", "Traitement par Umuline rapide avant les repas, et Lantus le soir au coucher."),
        ("Arrêt du Quasim LP 20 milligrammes pour inefficacité.", "Arrêt du Quasym LP 20 milligrammes pour inefficacité."),
        ("Analyse du gène codant pour l'époxyhydratase microsomale.", "Analyse du gène codant pour l'époxyde-hydratase microsomale."),
        ("Surveillance recommandée sous endapamide un virgule cinq mg.", "Surveillance recommandée sous indapamide un virgule cinq mg."),
    ];
    for (input, expected) in cases {
        assert_eq!(r.apply(input), expected, "input: {input}");
    }
}

/// The model glues "de ven" into "devant" (UltiMed rules v2.1.9): the
/// bundled rules give the "de" back, and leave a real "devant la" alone.
#[test]
fn bundled_rules_split_devant_venlafaxine() {
    let r = bundled();
    for (heard, want) in [
        (
            "Prescription devant la faxine.",
            "Prescription de venlafaxine.",
        ),
        ("sous devant la vaccine 75 mg", "sous de venlafaxine 75 mg"),
        ("Il attend devant la porte.", "Il attend devant la porte."),
    ] {
        assert_eq!(r.apply(heard), want, "input: {heard}");
    }
}

/// UltiMed v2.1.15 and v2.1.16 manual fixes heard in Plumed dictations.
#[test]
fn bundled_rules_fix_toux_and_aucun() {
    let r = bundled();
    for (heard, want) in [
        ("Pas de tout, pas de fièvre.", "Pas de toux, pas de fièvre."),
        ("auquain antécédent", "aucun antécédent"),
        ("auqua antécédent", "aucun antécédent"),
        ("pas du tout", "pas du tout"),
    ] {
        assert_eq!(r.apply(heard), want, "input: {heard}");
    }
}

/// A "before vowel" rule (version 2) eats the whitespace up to a word starting
/// with a vowel or h, and does not fire before any other word. Expected outputs
/// are those of the regex repo's Python engine on the same rules.
#[test]
fn before_vowel_rule() {
    let r = bundled();
    let cases = [
        ("un trocarde  Optique", "un trocart d'Optique"),
        ("Trocarde aspiration.", "Trocart d'aspiration."),
        ("un trocarde hélicoïdal", "un trocart d'hélicoïdal"),
        // Not before a vowel: the next manual rule ("trocarde" -> "trocart de") fires.
        ("un trocarde 5 mm", "un trocart de 5 mm"),
        ("trocarde-hybride", "trocarde-hybride"),
    ];
    for (input, expected) in cases {
        assert_eq!(r.apply(input), expected, "input: {input}");
    }
}

/// Every bundled rule has the expected shape and compiles. Slow (~35 s in
/// release), run with `cargo test --release -- --ignored`.
#[test]
#[ignore]
fn every_bundled_rule_compiles() {
    let r = bundled();
    let unusable: Vec<u32> = (0..r.len() as u32)
        .filter(|i| r.rule(*i).and_then(Rule::regex).is_none())
        .collect();
    assert!(unusable.is_empty(), "unusable rules: {unusable:?}");
}

/// Differential test against ParakeetWeb on a whole corpus: set
/// `PLUMED_DRUG_PARITY` to a JSON-lines file of `{"in": ..., "out": ...}`
/// produced by ParakeetWeb's `applyDrugRules`.
#[test]
#[ignore]
fn bundled_rules_match_parakeetweb_corpus() {
    let Ok(path) = std::env::var("PLUMED_DRUG_PARITY") else {
        return;
    };
    let r = bundled();
    let mut diffs = 0;
    let mut total = 0;
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let case: serde_json::Value = serde_json::from_str(line).unwrap();
        let (input, expected) = (case["in"].as_str().unwrap(), case["out"].as_str().unwrap());
        total += 1;
        let got = r.apply(input);
        if got != expected {
            diffs += 1;
            eprintln!("IN:   {input}\nJS:   {expected}\nRUST: {got}\n");
        }
    }
    assert_eq!(diffs, 0, "{diffs}/{total} differ");
}

#[test]
fn every_plumed_rule_compiles() {
    let bundled = Bundled::from_jsonl(&[crate::medical::data_set::PLUMED_RULES]);
    assert!(bundled.rules.iter().all(Option::is_some));
}

/// The app's own name, as the model hears it ("plume med", "plumes-aide").
#[test]
fn plumed_rules_spell_the_app_name() {
    let r = DrugRules::new(
        Arc::new(Bundled::from_jsonl(&[
            crate::medical::data_set::PLUMED_RULES,
        ])),
        &[],
    );
    for heard in [
        "plumed",
        "Plumed",
        "plume med",
        "Plumes med",
        "plume-méd",
        "plumes aide",
        "Plume-aide",
        "plumemed",
        "plumaide",
        "Plumaide",
        "plume mède",
        "plumes-mède",
        "plumède",
        "plumede",
        "plus mède",
        "Plus med",
    ] {
        assert_eq!(
            r.apply(&format!("dicté avec {heard}.")),
            "dicté avec Plumed.",
            "{heard}"
        );
    }
    assert_eq!(r.apply("une plume médicale"), "une plume médicale");
    assert_eq!(r.apply("une plume, aide"), "une plume, aide");
    assert_eq!(r.apply("plus médical"), "plus médical");
    assert_eq!(r.apply("plus méd."), "plus méd.");
}

/// GitHub refuses 0-byte release assets, so publish-medical-data.sh uploads
/// an empty rule file as a single newline: it must still mean "no rules".
#[test]
fn newline_only_rule_file_has_no_rules() {
    assert_eq!(Bundled::from_jsonl(&["\n"]).len(), 0);
}

fn two_rules() -> Bundled {
    let jsonl = [
        serde_json::json!({"pattern": pattern("veine lafaxine", &[]), "replacement": "venlafaxine"}),
        serde_json::json!({"pattern": pattern("tacadol", &["docteur "]), "replacement": "Takadol"}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    Bundled::from_jsonl(&[&jsonl])
}

#[test]
fn exporting_then_importing_the_rules_keeps_the_edits() {
    let base = two_rules();
    let edits = vec![
        RuleEdit {
            original: None,
            core: "ituximab".to_string(),
            replacement: "rituximab".to_string(),
            enabled: true,
        },
        RuleEdit {
            original: Some(pattern("veine lafaxine", &[])),
            core: "veine? lafaxine".to_string(),
            replacement: "venlafaxine".to_string(),
            enabled: true,
        },
        RuleEdit {
            original: Some(pattern("tacadol", &["docteur "])),
            core: "tacadol".to_string(),
            replacement: "Takadol".to_string(),
            enabled: false,
        },
    ];
    let exported = base.export_jsonl(&edits);
    assert_eq!(exported.lines().count(), 2);
    let imported = base.import_jsonl(&exported).unwrap();
    assert_eq!(imported, edits);
    // The changed rule keeps the bundled rule's boundaries.
    let changed = DrugRules::new(Arc::new(two_rules()), &imported);
    assert_eq!(changed.apply("sous vein lafaxine"), "sous venlafaxine");
}

#[test]
fn importing_the_bundled_rules_changes_nothing() {
    let base = two_rules();
    assert_eq!(base.import_jsonl(&base.export_jsonl(&[])), Ok(Vec::new()));
}

#[test]
fn importing_a_bare_core_adds_a_rule_and_bad_lines_are_reported() {
    let base = two_rules();
    let file = format!(
        "{}\n{}\n{}",
        serde_json::json!({"pattern": "veine lafaxine x", "replacement": "venlafaxine"}),
        "not json",
        serde_json::json!({"pattern": "(unclosed", "replacement": "x"}),
    );
    let errors = base.import_jsonl(&file).unwrap_err();
    assert_eq!(errors.len(), 2);
    assert!(errors[0].starts_with("line 2"));
    assert!(errors[1].starts_with("line 3"));
    let file = serde_json::json!({"pattern": "veine lafaxine x", "replacement": "venlafaxine"});
    let edits = base.import_jsonl(&file.to_string()).unwrap();
    assert_eq!(edits[0].original, None);
    assert_eq!(edits[0].core, "veine lafaxine x");
    assert_eq!(edits.iter().filter(|e| !e.enabled).count(), 2);
}
