//! Plumed: capital letter at the start of a line that follows a finished sentence.
//!
//! Dictation rules cannot uppercase (apps print `\u` literally), so "fin de
//! l'examen paragraphe suivant conclusion", which the rules turn into
//! "fin de l'examen.\n\nconclusion", would start its new paragraph in lowercase.
//! This step uppercases the first letter of a line when the last visible
//! character before the line break ends a sentence (`.`, `?`, `!`).
//! A plain line break after a comma or a word is left alone.

/// Characters that end a sentence before a line break.
const SENTENCE_ENDS: [char; 3] = ['.', '?', '!'];

/// "a.\n\nb" gives "a.\n\nB"; "a,\nb" and "a. b" are unchanged.
pub fn capitalize_new_paragraphs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut sentence_ended = false;
    let mut line_broken = false;
    for c in text.chars() {
        if c == '\n' {
            line_broken = sentence_ended;
            out.push(c);
            continue;
        }
        if c.is_whitespace() {
            out.push(c);
            continue;
        }
        if line_broken && c.is_lowercase() {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        sentence_ended = SENTENCE_ENDS.contains(&c);
        line_broken = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::capitalize_new_paragraphs;

    #[test]
    fn capitalizes_after_a_finished_sentence_and_a_line_break() {
        assert_eq!(
            capitalize_new_paragraphs("fin de l'examen.\n\nconclusion"),
            "fin de l'examen.\n\nConclusion"
        );
        assert_eq!(capitalize_new_paragraphs("a ?\nb"), "a ?\nB");
        assert_eq!(capitalize_new_paragraphs("a !\n  b"), "a !\n  B");
        assert_eq!(capitalize_new_paragraphs("a.\n\nécho"), "a.\n\nÉcho");
    }

    #[test]
    fn leaves_other_lines_alone() {
        // no sentence end before the break
        assert_eq!(capitalize_new_paragraphs("a,\nb"), "a,\nb");
        assert_eq!(capitalize_new_paragraphs("a\n\nb"), "a\n\nb");
        // no line break after the period
        assert_eq!(capitalize_new_paragraphs("a. b"), "a. b");
        // lines starting with something else than a letter
        assert_eq!(capitalize_new_paragraphs("a.\n- b"), "a.\n- b");
        assert_eq!(capitalize_new_paragraphs("a.\n5 mg"), "a.\n5 mg");
        // the first line is never touched
        assert_eq!(capitalize_new_paragraphs("début.\nSuite"), "début.\nSuite");
    }

    #[test]
    fn handles_every_paragraph() {
        assert_eq!(
            capitalize_new_paragraphs("a.\n\nb.\n\nc, d.\ne"),
            "a.\n\nB.\n\nC, d.\nE"
        );
    }
}
