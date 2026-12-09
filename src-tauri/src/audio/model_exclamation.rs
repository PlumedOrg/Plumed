//! Plumed fork (written with Claude Code): the model sometimes writes an
//! exclamation mark nobody dictated ("Il va bien ! Il mange."), which has no
//! place in a medical report. Run on the model's text before the formatting
//! rules, so a dictated "point d'exclamation" (turned into "!" by a dictation
//! rule) is kept.
//!
//! - inside a line, "A ! B" becomes "A, b": the next word loses the capital
//!   the model gave it as a sentence start, unless it looks like an acronym or
//!   holds a digit ("SDRE", "J5");
//! - at the end of a line, "A !" becomes "A.";
//! - next to other punctuation ("A !, b", "A. !"), the "!" is dropped.

/// Punctuation after which an exclamation mark adds nothing.
const ENDS_A_CLAUSE: &[char] = &['.', '?', '…', ':', ';', ','];

/// Punctuation a "!" can sit right before without needing a comma.
const CLOSES_OR_SEPARATES: &[char] = &['.', '?', '…', ':', ';', ',', ')', ']', '»', '"'];

/// Replaces every exclamation mark of `text` with a comma or a period.
pub fn soften_exclamations(text: &str) -> String {
    if !text.contains('!') {
        return text.to_string();
    }
    text.split('\n')
        .map(soften_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn soften_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 1);
    let mut rest = line;
    while let Some(pos) = rest.find('!') {
        out.push_str(&rest[..pos]);
        out.truncate(out.trim_end().len());
        let after = rest[pos..].trim_start_matches(|c: char| c == '!' || c.is_whitespace());
        let previous = out.chars().last();
        let after_clause_end = previous.is_some_and(|c| ENDS_A_CLAUSE.contains(&c));
        rest = match after.chars().next() {
            None => {
                if previous.is_some() && !after_clause_end {
                    out.push('.');
                }
                after
            }
            Some(next) if CLOSES_OR_SEPARATES.contains(&next) => after,
            Some(_) if previous.is_none() => after,
            Some(_) if after_clause_end => {
                out.push(' ');
                after
            }
            Some(_) => {
                out.push_str(", ");
                let (word, tail) =
                    after.split_at(after.find(char::is_whitespace).unwrap_or(after.len()));
                out.push_str(&lowercase_sentence_start(word));
                tail
            }
        };
    }
    out.push_str(rest);
    out
}

/// "Le" gives "le", "L'examen" gives "l'examen"; "SDRE", "IgE" and "J5" stay.
fn lowercase_sentence_start(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let rest = chars.as_str();
    let plain_capitalized =
        first.is_uppercase() && !rest.chars().any(|c| c.is_uppercase() || c.is_ascii_digit());
    if plain_capitalized {
        first.to_lowercase().chain(rest.chars()).collect()
    } else {
        word.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::soften_exclamations;

    #[test]
    fn an_exclamation_inside_a_line_becomes_a_comma() {
        assert_eq!(
            soften_exclamations("Il va bien ! Il mange."),
            "Il va bien, il mange."
        );
        assert_eq!(
            soften_exclamations("Il va bien! Il mange."),
            "Il va bien, il mange."
        );
        assert_eq!(
            soften_exclamations("Super !! L'examen est normal"),
            "Super, l'examen est normal"
        );
        assert_eq!(soften_exclamations("Bien ! À demain"), "Bien, à demain");
    }

    #[test]
    fn an_exclamation_ending_a_line_becomes_a_period() {
        assert_eq!(soften_exclamations("Il va bien !"), "Il va bien.");
        assert_eq!(soften_exclamations("Il va bien!"), "Il va bien.");
        assert_eq!(soften_exclamations("Il va bien ! "), "Il va bien.");
        assert_eq!(soften_exclamations("Oui !\nIl mange !"), "Oui.\nIl mange.");
    }

    #[test]
    fn acronyms_and_codes_keep_their_capitals() {
        assert_eq!(
            soften_exclamations("Admis ! SDRE levée"),
            "Admis, SDRE levée"
        );
        assert_eq!(
            soften_exclamations("Vu ! J5 de traitement"),
            "Vu, J5 de traitement"
        );
        assert_eq!(
            soften_exclamations("Dosage ! IgE élevées"),
            "Dosage, IgE élevées"
        );
    }

    #[test]
    fn an_exclamation_next_to_other_punctuation_is_dropped() {
        assert_eq!(soften_exclamations("Bien !, il mange"), "Bien, il mange");
        assert_eq!(soften_exclamations("Bien. ! Il mange"), "Bien. Il mange");
        assert_eq!(soften_exclamations("Bien ?!"), "Bien ?");
        assert_eq!(soften_exclamations("(super !) oui"), "(super) oui");
        assert_eq!(soften_exclamations("! Il mange"), "Il mange");
        assert_eq!(soften_exclamations("!"), "");
    }

    #[test]
    fn text_without_exclamation_is_unchanged() {
        assert_eq!(
            soften_exclamations("Il va bien. Il mange."),
            "Il va bien. Il mange."
        );
        assert_eq!(soften_exclamations(""), "");
    }

    #[test]
    fn softening_twice_changes_nothing() {
        for text in [
            "Il va bien ! Il mange !",
            "Oui !\n! Non",
            "Bien ?! Super !, oui",
        ] {
            let once = soften_exclamations(text);
            assert_eq!(soften_exclamations(&once), once);
        }
    }
}
