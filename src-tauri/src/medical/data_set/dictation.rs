//! The dictation rules as a downloadable set (`dictation-rules` release):
//! one file, `dictation_rules.csv` of the rules repo, parsed by
//! [`crate::medical::dictation_rules`]. The seeded rules the user never
//! edited follow the set in use at each startup
//! (`formatting_rules::update_default_rules`). Written with Claude Code.

use super::{check_size, check_unusable, Kind, Spec};
use crate::medical::dictation_rules::{rules_of, BUNDLED_CSV};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Version of the bundled dictation rules, the same shape as a manifest version.
pub const BUNDLED_DICTATION_VERSION: &str = "2026.12.02.1";

pub const DICTATION_FILE: &str = "dictation_rules.csv";

/// The manifest names differ from the medical data ones, so files picked by
/// hand tell which set they are.
const DICTATION_SPEC: Spec = Spec {
    name: "dictation-rules",
    bundled_version: BUNDLED_DICTATION_VERSION,
    manifest_file: "dictation_rules_manifest.json",
    signature_file: "dictation_rules_manifest.json.minisig",
    allowed: &[DICTATION_FILE],
    required: &[DICTATION_FILE],
};

#[derive(Debug)]
pub struct DictationData {
    downloaded: Option<String>,
    pub csv: Cow<'static, str>,
}

static ACTIVE_DICTATION: Mutex<Option<Arc<DictationData>>> = Mutex::new(None);

impl Kind for DictationData {
    const SPEC: &'static Spec = &DICTATION_SPEC;

    fn bundled() -> Self {
        Self {
            downloaded: None,
            csv: Cow::Borrowed(BUNDLED_CSV),
        }
    }

    /// Refused when it lost half of the bundled rules, or when more than a
    /// few of its regexes do not compile.
    fn from_files(version: &str, mut files: HashMap<String, String>) -> Result<Self, String> {
        let csv = files
            .remove(DICTATION_FILE)
            .ok_or(format!("{DICTATION_FILE} missing"))?;
        let rules = rules_of(&csv);
        let unusable = rules
            .iter()
            .filter(|rule| crate::formatting_rules::RuleRegex::new(&rule.trigger).is_err())
            .count();
        check_unusable("dictation rules", unusable, rules.len())?;
        check_size("dictation rules", rules.len(), rules_of(BUNDLED_CSV).len())?;
        Ok(Self {
            downloaded: Some(version.to_string()),
            csv: Cow::Owned(csv),
        })
    }

    fn bundled_files() -> HashMap<String, String> {
        HashMap::from([(DICTATION_FILE.to_string(), BUNDLED_CSV.to_string())])
    }

    fn downloaded(&self) -> Option<&str> {
        self.downloaded.as_deref()
    }

    fn slot() -> &'static Mutex<Option<Arc<Self>>> {
        &ACTIVE_DICTATION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(csv: &str) -> HashMap<String, String> {
        HashMap::from([(DICTATION_FILE.to_string(), csv.to_string())])
    }

    #[test]
    fn the_bundled_rules_pass_the_checks() {
        let data = DictationData::from_files("2099.01.01", files(BUNDLED_CSV)).unwrap();
        assert_eq!(data.downloaded(), Some("2099.01.01"));
        assert_eq!(rules_of(&data.csv).len(), rules_of(BUNDLED_CSV).len());
    }

    #[test]
    fn a_truncated_or_broken_set_is_refused() {
        let header = "id,remplacement,regex,example_pre,example_post\n";
        let rows = |count: usize, trigger: &str| -> String {
            let rows = (0..count).map(|i| format!("r{i},x,\"{trigger}{i}\",a,b\n"));
            header.to_string() + &rows.collect::<String>()
        };
        let bundled = rules_of(BUNDLED_CSV).len();
        let error =
            DictationData::from_files("2099.01.01", files(&rows(bundled / 3, "w"))).unwrap_err();
        assert!(error.contains("entries"), "{error}");

        // unclosed groups do not compile
        let broken = rows(bundled, "(w");
        let error = DictationData::from_files("2099.01.01", files(&broken)).unwrap_err();
        assert!(error.contains("unusable"), "{error}");

        let error = DictationData::from_files("2099.01.01", HashMap::new()).unwrap_err();
        assert!(error.contains("missing"), "{error}");
    }
}
