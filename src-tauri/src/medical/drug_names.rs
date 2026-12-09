//! Drug names written the way a report wants them (Corrections, a clean-up
//! option run after grammar): an international nonproprietary name (DCI) in
//! its capitals ("paracétamol" gives "PARACÉTAMOL"), a brand followed by its
//! substances ("Doliprane" gives "Doliprane® (PARACÉTAMOL)").
//!
//! The lists come from the BDPM, built by `scripts/build-drug-names.py` into
//! `medical-data/drug-names/`, and are part of the updatable medical data
//! set (`data_set::ActiveData::drug_names`, files `DCI_FILE`, `BRANDS_FILE`):
//! `dci.txt` (one name per line) and `brands.tsv`
//! (brand, substances, folded words that turn the brand off when they follow
//! it, as in "Dafalgan codéine" whose substances are not Doliprane's). Names
//! that are also common words, first names or places are left out there.
//!
//! Matching ignores case and accents, works on whole words, and takes the
//! longest name first. A hyphen and a space are the same separator
//! ("Solu Medrol" is SOLU-MEDROL). Running it twice changes nothing: a brand
//! already followed by "®" or by its substances in parentheses is left alone,
//! and a DCI is written the same way again.

use super::drug_rules::{fold, is_apostrophe, is_word_char};
use std::collections::HashMap;

/// What separates two words of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sep {
    /// Spaces or one hyphen.
    Space,
    Apostrophe,
    /// A comma, then spaces or nothing.
    Comma,
}

#[derive(Debug)]
enum Kind {
    Dci(String),
    Brand {
        substances: String,
        stops: Vec<String>,
    },
}

#[derive(Debug)]
struct Name {
    /// Folded words after the first one, each with the separator before it.
    rest: Vec<(Sep, String)>,
    kind: Kind,
}

/// A word of the text and what follows it, up to the next word.
struct Word {
    start: usize,
    end: usize,
    folded: String,
    /// `None` when what follows cannot sit inside a name (a line break,
    /// punctuation) or nothing follows.
    sep: Option<Sep>,
}

fn separator(gap: &str) -> Option<Sep> {
    let after_comma = gap.strip_prefix(',');
    let blank = |s: &str| {
        s.chars()
            .all(|c| c.is_whitespace() && c != '\n' && c != '\r')
    };
    match gap {
        "-" => Some(Sep::Space),
        _ if !gap.is_empty() && blank(gap) => Some(Sep::Space),
        _ if gap.chars().count() == 1 && gap.chars().all(is_apostrophe) => Some(Sep::Apostrophe),
        _ if after_comma.is_some_and(blank) => Some(Sep::Comma),
        _ => None,
    }
}

fn words(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (start, i < text.len() && is_word_char(c)) {
            (None, true) => start = Some(i),
            (Some(s), false) => {
                words.push(Word {
                    start: s,
                    end: i,
                    folded: fold(&text[s..i]),
                    sep: None,
                });
                start = None;
            }
            _ => {}
        }
    }
    for i in 1..words.len() {
        words[i - 1].sep = separator(&text[words[i - 1].end..words[i].start]);
    }
    words
}

/// The drug names of a data set, indexed for [`DrugNames::apply`].
#[derive(Debug)]
pub struct DrugNames {
    /// Names by their first folded word, longest first.
    by_first: HashMap<String, Vec<Name>>,
    dci: usize,
    brands: usize,
    /// Lines that cannot be matched (punctuation inside a name, a brand
    /// line without substances).
    unusable: usize,
}

impl DrugNames {
    /// The lists from `dci.txt` and `brands.tsv` text.
    pub fn parse(dci: &str, brands: &str) -> Self {
        let mut names = Self {
            by_first: HashMap::new(),
            dci: 0,
            brands: 0,
            unusable: 0,
        };
        for name in dci.lines().map(str::trim).filter(|l| !l.is_empty()) {
            names.dci += 1;
            names.add(name, Kind::Dci(name.to_string()));
        }
        for line in brands.lines().filter(|l| !l.trim().is_empty()) {
            names.brands += 1;
            let mut fields = line.split('\t');
            let brand = fields.next().unwrap_or("").trim();
            let substances = fields.next().unwrap_or("").trim();
            if substances.is_empty() {
                names.unusable += 1;
                continue;
            }
            let stops = fields.next().unwrap_or("").split_whitespace();
            let kind = Kind::Brand {
                substances: substances.to_string(),
                stops: stops.map(str::to_string).collect(),
            };
            names.add(brand, kind);
        }
        for list in names.by_first.values_mut() {
            list.sort_by_key(|n| std::cmp::Reverse(n.rest.len()));
        }
        names
    }

    fn add(&mut self, written: &str, kind: Kind) {
        match Self::split(written) {
            Some((first, rest)) => self
                .by_first
                .entry(first)
                .or_default()
                .push(Name { rest, kind }),
            None => self.unusable += 1,
        }
    }

    /// Active substance lines.
    pub fn dci_count(&self) -> usize {
        self.dci
    }

    /// Brand lines.
    pub fn brand_count(&self) -> usize {
        self.brands
    }

    /// Lines that cannot be matched.
    pub fn unusable(&self) -> usize {
        self.unusable
    }

    /// The first folded word and the others with their separators, `None`
    /// for a name that cannot be matched (empty, or punctuation inside).
    fn split(written: &str) -> Option<(String, Vec<(Sep, String)>)> {
        let mut words = words(written).into_iter();
        let first = words.next()?;
        if first.start != 0 {
            return None;
        }
        let mut sep = first.sep;
        let mut rest = Vec::new();
        for word in words {
            rest.push((sep?, word.folded));
            sep = word.sep;
        }
        Some((first.folded, rest))
    }

    /// The longest enabled name starting at word `i`, with its last word.
    fn find(&self, words: &[Word], i: usize, dci: bool, brands: bool) -> Option<(&Name, usize)> {
        self.by_first
            .get(&words[i].folded)?
            .iter()
            .find_map(|name| {
                let enabled = match name.kind {
                    Kind::Dci(_) => dci,
                    Kind::Brand { .. } => brands,
                };
                let last = i + name.rest.len();
                let matches = enabled
                    && last < words.len()
                    && name.rest.iter().enumerate().all(|(k, (sep, word))| {
                        words[i + k].sep == Some(*sep) && words[i + k + 1].folded == *word
                    });
                matches.then_some((name, last))
            })
    }
}

/// Whether the brand is already followed by "®" or by its substances in
/// parentheses, so the text was annotated before.
fn already_annotated(after: &str, substances: &str) -> bool {
    if after.starts_with('®') {
        return true;
    }
    let Some(inside) = after.trim_start().strip_prefix('(') else {
        return false;
    };
    inside
        .split_once(')')
        .is_some_and(|(inside, _)| fold(inside.trim()) == fold(substances))
}

/// Whether the word after the brand (`next`, after `sep`) turns it off.
fn stopped(sep: Option<Sep>, next: Option<&Word>, stops: &[String]) -> bool {
    sep == Some(Sep::Space) && next.is_some_and(|w| stops.contains(&w.folded))
}

fn push_capitalized(out: &mut String, word: &str) {
    let mut chars = word.chars();
    if let Some(first) = chars.next() {
        out.extend(first.to_uppercase());
        out.push_str(chars.as_str());
    }
}

impl DrugNames {
    /// Writes the DCIs in capitals (`dci`) and annotates the brands (`brands`).
    pub fn apply(&self, text: &str, dci: bool, brands: bool) -> String {
        if !dci && !brands {
            return text.to_string();
        }
        let words = words(text);
        let mut out = String::with_capacity(text.len() + 32);
        let mut copied = 0;
        let mut i = 0;
        while i < words.len() {
            let Some((name, last)) = self.find(&words, i, dci, brands) else {
                i += 1;
                continue;
            };
            let (start, end) = (words[i].start, words[last].end);
            match &name.kind {
                Kind::Dci(written) => {
                    out.push_str(&text[copied..start]);
                    out.push_str(written);
                    copied = end;
                }
                Kind::Brand { substances, stops } => {
                    let skip = already_annotated(&text[end..], substances)
                        || stopped(words[last].sep, words.get(last + 1), stops);
                    if !skip {
                        out.push_str(&text[copied..start]);
                        push_capitalized(&mut out, &text[start..end]);
                        out.push_str("® (");
                        out.push_str(substances);
                        out.push(')');
                        copied = end;
                    }
                }
            }
            i = last + 1;
        }
        out.push_str(&text[copied..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::data_set::{bundled_drug_names, BUNDLED_BRANDS, BUNDLED_DCI};
    use super::*;

    fn apply(text: &str, dci: bool, brands: bool) -> String {
        bundled_drug_names().apply(text, dci, brands)
    }

    fn both(text: &str) -> String {
        apply(text, true, true)
    }

    #[test]
    fn brands_get_their_substances() {
        assert_eq!(both("Doliprane 1 g"), "Doliprane® (PARACÉTAMOL) 1 g");
        assert_eq!(both("du doliprane."), "du Doliprane® (PARACÉTAMOL).");
        assert_eq!(both("Oxycontin LP"), "Oxycontin® (OXYCODONE) LP");
        assert_eq!(both("Ixprim"), "Ixprim® (PARACÉTAMOL, TRAMADOL)");
        assert_eq!(
            both("de l'Oxycontin"),
            "de l'Oxycontin® (OXYCODONE)",
            "an elided article is not part of the name"
        );
    }

    #[test]
    fn hyphenated_brands_match_with_a_hyphen_or_a_space() {
        let annotated = both("Solu-Medrol");
        assert!(annotated.starts_with("Solu-Medrol® ("), "{annotated}");
        assert!(both("solu medrol").starts_with("Solu medrol® ("));
    }

    #[test]
    fn a_following_word_can_turn_a_brand_off() {
        assert_eq!(both("Dafalgan codéine"), "Dafalgan CODÉINE");
        assert!(both("Dafalgan 1 g").starts_with("Dafalgan® ("));
    }

    #[test]
    fn dcis_are_written_in_capitals() {
        assert_eq!(both("paracétamol 1 g"), "PARACÉTAMOL 1 g");
        assert_eq!(both("paracetamol"), "PARACÉTAMOL");
        assert_eq!(both("acide valproïque"), "ACIDE VALPROÏQUE");
        assert_eq!(both("sel de lithium"), "sel de LITHIUM");
    }

    #[test]
    fn common_words_are_left_alone() {
        for text in ["le fer", "Diane", "la dopamine", "Jasmine", "Modane"] {
            assert_eq!(both(text), text);
        }
    }

    #[test]
    fn names_are_whole_words_on_one_line() {
        assert_eq!(both("dolipranes"), "dolipranes");
        assert_eq!(both("acide\nvalproïque"), "acide\nvalproïque");
    }

    #[test]
    fn each_option_works_alone() {
        let text = "Doliprane et paracétamol";
        assert_eq!(apply(text, true, false), "Doliprane et PARACÉTAMOL");
        assert_eq!(
            apply(text, false, true),
            "Doliprane® (PARACÉTAMOL) et paracétamol"
        );
        assert_eq!(apply(text, false, false), text);
    }

    #[test]
    fn annotated_brands_stay_as_they_are() {
        for text in [
            "Doliprane® (PARACÉTAMOL)",
            "Doliprane®",
            "Doliprane (paracétamol)",
        ] {
            assert_eq!(apply(text, false, true), text);
        }
    }

    #[test]
    fn every_bundled_name_can_match() {
        let names = bundled_drug_names();
        assert_eq!(names.unusable(), 0);
        let indexed: usize = names.by_first.values().map(Vec::len).sum();
        assert_eq!(indexed, names.dci_count() + names.brand_count());
    }

    #[test]
    fn lines_that_cannot_match_are_counted() {
        let names = DrugNames::parse("paracétamol\nfoo.bar\n\n", "Doliprane\tPARACÉTAMOL\nVide\n");
        assert_eq!((names.dci_count(), names.brand_count()), (2, 2));
        assert_eq!(
            names.unusable(),
            2,
            "a dot inside a name, a brand without substances"
        );
        assert_eq!(
            names.apply("doliprane", true, true),
            "Doliprane® (PARACÉTAMOL)"
        );
    }

    #[test]
    fn each_dci_has_one_spelling() {
        // Two spellings of one folded name (FEXOFENADINE, FEXOFÉNADINE) would
        // make the canonical form depend on file order and flip on a second
        // pass: scripts/build-drug-names.py keeps the most accented one.
        let mut seen = std::collections::HashSet::new();
        for dci in BUNDLED_DCI.lines().filter(|l| !l.trim().is_empty()) {
            assert!(seen.insert(fold(dci)), "{dci} has another spelling");
        }
    }

    #[test]
    fn every_bundled_name_is_stable_on_a_second_pass() {
        let brands = BUNDLED_BRANDS.lines().filter_map(|l| l.split('\t').next());
        for name in BUNDLED_DCI
            .lines()
            .filter(|l| !l.trim().is_empty())
            .chain(brands)
        {
            let text = format!("Prendre {} le matin", name.to_lowercase());
            let once = both(&text);
            assert_ne!(once, text, "{name} did not match");
            assert_eq!(both(&once), once, "{name} changed again");
        }
    }
}
