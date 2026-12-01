//! Regex of a formatting rule: the `regex` crate when the pattern compiles
//! there (linear time), else `fancy_regex`, which adds lookarounds and
//! backreferences (`(?<!pas )de points?`). Both take the same replacement
//! syntax (`$1`, `${name}`, `$$`).

use std::borrow::Cow;

#[derive(Clone, Debug)]
pub(crate) enum RuleRegex {
    Plain(regex::Regex),
    Fancy(fancy_regex::Regex),
}

impl RuleRegex {
    /// The error of the `regex` crate is reported when neither compiles, since
    /// it describes ordinary mistakes (unbalanced parentheses) best.
    pub(crate) fn new(pattern: &str) -> Result<Self, String> {
        match regex::Regex::new(pattern) {
            Ok(re) => Ok(Self::Plain(re)),
            Err(plain_error) => fancy_regex::Regex::new(pattern)
                .map(Self::Fancy)
                .map_err(|_| plain_error.to_string()),
        }
    }

    #[cfg(test)]
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Plain(re) => re.as_str(),
            Self::Fancy(re) => re.as_str(),
        }
    }

    /// A fancy pattern that hits its backtracking limit leaves the text as is.
    pub(crate) fn replace_all<'t>(&self, text: &'t str, replacement: &str) -> Cow<'t, str> {
        match self {
            Self::Plain(re) => re.replace_all(text, replacement),
            Self::Fancy(re) => re
                .try_replacen(text, 0, replacement)
                .unwrap_or(Cow::Borrowed(text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_patterns_use_the_regex_crate() {
        assert!(matches!(RuleRegex::new(r"a(\d)"), Ok(RuleRegex::Plain(_))));
    }

    #[test]
    fn lookarounds_fall_back_to_fancy_regex() {
        let re = RuleRegex::new(r"(?i)(?<!pas )\bde points?\b(?! d')").unwrap();
        assert!(matches!(re, RuleRegex::Fancy(_)));
        assert_eq!(re.replace_all("Plan de points 1", ":"), "Plan : 1");
        assert_eq!(re.replace_all("pas de points", ":"), "pas de points");
        assert_eq!(
            re.replace_all("de points d'appel", ":"),
            "de points d'appel"
        );
    }

    #[test]
    fn fancy_replacement_takes_groups() {
        let re = RuleRegex::new(r"(?<=J)\s+(\d+)").unwrap();
        assert_eq!(re.replace_all("J 5", "$1"), "J5");
    }

    #[test]
    fn invalid_patterns_report_the_regex_error() {
        let error = RuleRegex::new("(").unwrap_err();
        assert!(error.contains("unclosed group"), "{error}");
    }
}
