//! Plumed fork (written with Claude Code): hesitating before a noun often
//! repeats its determiner or preposition ("du du foie", "le, le patient",
//! "de de de la fièvre"), which the model writes as heard. French never
//! repeats these words, so a run of the same one becomes a single word:
//! "du du foie" gives "du foie", "Le... le patient" gives "Le patient".
//!
//! Only a run of the same word merges, whatever its case, when every word but
//! the last carries nothing but hesitation punctuation (",", "…", "...");
//! the first word's spelling and the last word's punctuation are kept
//! ("Du, du." gives "Du."). Pronouns are left alone: "nous nous levons" and
//! "vous vous" are correct French. Run with the hesitation filter, on the
//! model's text, before the formatting rules.

/// Determiners and prepositions French never doubles.
const WORDS: &[&str] = &[
    "le", "la", "les", "un", "une", "des", "du", "de", "au", "aux", "ce", "cet", "cette", "ces",
    "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre", "nos", "votre", "vos",
    "leur", "leurs", "à", "en", "dans", "sur", "pour", "avec", "par", "et",
];

/// What a hesitated word may carry before its repetition.
const HESITATION_MARKS: &[&str] = &["", ",", "…", "..."];

pub fn collapse_repeated_determiners(text: &str) -> String {
    text.split('\n')
        .map(collapse_line)
        .collect::<Vec<_>>()
        .join("\n")
}

/// "du," gives ("du", ","); `None` unless the word is in `WORDS` and only
/// punctuation follows it.
fn split_word(token: &str) -> Option<(&str, &str)> {
    let end = token
        .char_indices()
        .find(|(_, c)| !c.is_alphabetic())
        .map_or(token.len(), |(i, _)| i);
    let (word, rest) = token.split_at(end);
    let known = WORDS.contains(&word.to_lowercase().as_str());
    let only_punctuation = rest.chars().all(|c| ",.…;:!?".contains(c));
    (known && only_punctuation).then_some((word, rest))
}

/// Rewrites only the runs it merges, so spacing elsewhere is kept as is.
fn collapse_line(line: &str) -> String {
    // (start, end) byte offsets of each whitespace separated token.
    let tokens: Vec<(usize, usize)> = line
        .split_whitespace()
        .map(|token| {
            let start = token.as_ptr() as usize - line.as_ptr() as usize;
            (start, start + token.len())
        })
        .collect();
    let mut out = String::with_capacity(line.len());
    let mut copied = 0;
    let mut i = 0;
    while i < tokens.len() {
        let (start, end) = tokens[i];
        let Some((word, mut rest)) = split_word(&line[start..end]) else {
            i += 1;
            continue;
        };
        let lower = word.to_lowercase();
        let mut next = i + 1;
        while next < tokens.len() && HESITATION_MARKS.contains(&rest) {
            let (s, e) = tokens[next];
            match split_word(&line[s..e]) {
                Some((again, again_rest)) if again.to_lowercase() == lower => {
                    rest = again_rest;
                    next += 1;
                }
                _ => break,
            }
        }
        if next > i + 1 {
            out.push_str(&line[copied..start]);
            out.push_str(word);
            out.push_str(rest);
            copied = tokens[next - 1].1;
        }
        i = next;
    }
    out.push_str(&line[copied..]);
    out
}

#[cfg(test)]
mod tests {
    use super::collapse_repeated_determiners as collapse;

    #[test]
    fn a_doubled_determiner_becomes_one() {
        assert_eq!(collapse("une prise du du foie"), "une prise du foie");
        assert_eq!(collapse("de de la fièvre"), "de la fièvre");
        assert_eq!(collapse("le le patient"), "le patient");
    }

    #[test]
    fn longer_runs_become_one() {
        assert_eq!(collapse("de de de de la fièvre"), "de la fièvre");
        assert_eq!(collapse("dans dans dans la chambre"), "dans la chambre");
    }

    #[test]
    fn case_and_hesitation_punctuation() {
        assert_eq!(collapse("Le le patient"), "Le patient");
        assert_eq!(collapse("Le, le patient"), "Le patient");
        assert_eq!(collapse("du… du... du foie"), "du foie");
        assert_eq!(collapse("à la fin du, du."), "à la fin du.");
    }

    #[test]
    fn a_sentence_end_between_them_keeps_both() {
        assert_eq!(
            collapse("il en reste de. De plus"),
            "il en reste de. De plus"
        );
    }

    #[test]
    fn different_words_and_pronouns_stay() {
        assert_eq!(collapse("de la la"), "de la");
        assert_eq!(collapse("le la"), "le la");
        assert_eq!(collapse("nous nous levons"), "nous nous levons");
        assert_eq!(collapse("vous vous"), "vous vous");
        assert_eq!(collapse("dude du"), "dude du");
    }

    #[test]
    fn lines_are_kept() {
        assert_eq!(collapse("le le foie\ndu du rein\n"), "le foie\ndu rein\n");
    }

    #[test]
    fn spacing_outside_a_run_is_kept() {
        assert_eq!(collapse("Bilan :\tdu  du foie  ok"), "Bilan :\tdu foie  ok");
    }
}
