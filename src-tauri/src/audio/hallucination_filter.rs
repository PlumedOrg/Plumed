// Plumed fork (written with Claude Code): drops what the model makes up from
// noise the silence gate lets through (a fan, a breath, a click): short English
// words such as "Thank you.", "Yeah.", "Oh.", "I.".
//
// Confidence alone cannot tell them apart from real lone words: on 500 real
// French speech excerpts of 0.5 to 4 s (energy islands cut from ParakeetWeb's
// french_medical clips), "least confident word under 0.3" also dropped lone drug
// names ("Colchicine." 0.05, "Ramipril" 0.10). So a transcript is dropped only
// when it is short, unsure AND made only of the words the model invents from
// noise. On 170 synthetic noise clips this catches all 14 such transcripts left
// after the silence gate and the hesitation filter, and none of the 500 excerpts.

use log::debug;

/// Transcripts of at most this many words can be dropped: longer ones are
/// real speech, even when a word is unsure.
const MAX_WORDS: usize = 3;
/// Dropped only when the least confident word is under this (each word's
/// lowest token probability). Measured: words made up from noise 0.04 to 0.25.
const MIN_CONFIDENCE: f32 = 0.3;
/// The words the model made up from noise, lowercase without punctuation
/// ("Thank you.", "All right.", "Yeah.", "Oh.", "I.", "S."). Hesitations it
/// also makes up ("Uh", "Hmm", "Ha ha!", "AHHHH") are removed by the
/// hesitation filter (`clean_recording`).
const NOISE_WORDS: &[&str] = &["thank", "you", "all", "right", "yeah", "oh", "i", "s"];

fn is_noise_word(word: &str) -> bool {
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
    NOISE_WORDS.contains(&bare.to_lowercase().as_str())
}

/// Whether a transcript, given as its words' confidences (`word_confidences`
/// of a `TranscriptionResult`), is a short, unsure transcript of words the
/// model makes up from noise.
pub fn is_hallucination(word_confidences: &[(String, f32)]) -> bool {
    if word_confidences.is_empty() || word_confidences.len() > MAX_WORDS {
        return false;
    }
    let lowest = word_confidences
        .iter()
        .map(|(_, confidence)| *confidence)
        .fold(f32::INFINITY, f32::min);
    let made_up =
        lowest < MIN_CONFIDENCE && word_confidences.iter().all(|(word, _)| is_noise_word(word));
    if made_up {
        debug!(
            "Hallucination filter: {} words, lowest confidence {lowest:.2}, dropped",
            word_confidences.len()
        );
    }
    made_up
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[(&str, f32)]) -> Vec<(String, f32)> {
        list.iter().map(|(w, c)| (w.to_string(), *c)).collect()
    }

    #[test]
    fn unsure_noise_words_are_dropped() {
        assert!(is_hallucination(&words(&[("Thank", 0.04), ("you.", 0.9)])));
        assert!(is_hallucination(&words(&[("All", 0.09), ("right.", 0.08)])));
        assert!(is_hallucination(&words(&[("Yeah.", 0.22)])));
        assert!(is_hallucination(&words(&[("S.", 0.21)])));
    }

    #[test]
    fn real_words_confident_or_longer_transcripts_are_kept() {
        // Lone drug names can be as unsure as noise words.
        assert!(!is_hallucination(&words(&[("Ramipril", 0.10)])));
        assert!(!is_hallucination(&words(&[("Colchicine.", 0.05)])));
        assert!(!is_hallucination(&words(&[("Oh,", 0.2), ("virgule", 0.9)])));
        // A confident "yeah" was really said.
        assert!(!is_hallucination(&words(&[("Yeah.", 0.95)])));
        assert!(!is_hallucination(&words(&[
            ("Thank", 0.1),
            ("you", 0.9),
            ("all", 0.9),
            ("right", 0.9)
        ])));
        assert!(!is_hallucination(&[]));
    }
}
