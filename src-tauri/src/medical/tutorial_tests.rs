//! Plumed fork (written with Claude Code): the tutorial sentences
//! (`src/features/tutorial/tutorial-steps.json`, read by the tutorial page)
//! must still give their target through the default corrections, so a change
//! of the bundled dictation rules that breaks a tutorial step fails here.

use crate::formatting_rules::{apply_formatting, FormattingSettings};
use serde::Deserialize;

const STEPS: &str = include_str!("../../../src/features/tutorial/tutorial-steps.json");

#[derive(Deserialize)]
struct Step {
    section: String,
    commands: Vec<String>,
    read: String,
    target: String,
}

fn steps() -> Vec<Step> {
    serde_json::from_str(STEPS).expect("tutorial-steps.json")
}

/// Same comparison as `writesTarget` in `tutorial-progress.ts`: case, curly
/// apostrophes and spaces (no-break ones included) do not matter, line breaks do.
fn normalize(text: &str) -> String {
    text.replace(['\u{2019}', '\u{2018}'], "'")
        .split('\n')
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_lowercase()
}

#[test]
fn every_tutorial_sentence_gives_its_target() {
    let failures: Vec<String> = steps()
        .into_iter()
        .filter(|step| step.section != "template")
        .filter_map(|step| {
            let written = apply_formatting(step.read.clone(), &FormattingSettings::default());
            (!normalize(&written).contains(&normalize(&step.target)))
                .then(|| format!("{:?} -> {written:?}, expected {:?}", step.read, step.target))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_template_step_says_a_bundled_trigger() {
    let triggers: Vec<String> = super::text_templates::BUNDLED
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).unwrap()["trigger"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    let template_steps: Vec<Step> = steps()
        .into_iter()
        .filter(|step| step.section == "template")
        .collect();
    assert_eq!(template_steps.len(), 1);
    assert_eq!(template_steps[0].commands, [template_steps[0].read.clone()]);
    assert!(triggers.contains(&template_steps[0].read), "{triggers:?}");
}

#[test]
fn normalize_ignores_case_and_spaces_but_keeps_line_breaks() {
    assert_eq!(
        normalize("  Traitement\u{a0}:  paracétamol "),
        "traitement : paracétamol"
    );
    assert_eq!(normalize("Fin\n\nConclusion"), "fin\n\nconclusion");
    assert_eq!(normalize("l\u{2019}examen"), "l'examen");
}
