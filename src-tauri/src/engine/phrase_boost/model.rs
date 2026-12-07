//! Phrase list entry points on upstream's engine types. Kept in this module
//! (written with Claude Code) so the upstream engine files only gain the
//! `phrase_trie` field and the decode hook.
//!
//! Hybrid boosting, chosen from a benchmark on 200 UltiMed validation clips
//! (see docs/ARCHITECTURE.md): upstream's dictionary boost is strong and rank gated,
//! right for a few user words but raising the WER with a ~77k phrase list,
//! where this gentler, min-p gated trie lowers it.

use super::build_trie;
use super::list::DefaultOverrides;
use crate::engine::types::{ParakeetEngine, ParakeetModel};

impl ParakeetModel {
    /// Boost the phrases of a ParakeetWeb list, on top of the dictionary. An
    /// empty list turns phrase list boosting off.
    /// `overrides` replace the list's default weight and min-p.
    pub fn set_boost_list(&mut self, raw: &str, overrides: DefaultOverrides) {
        self.phrase_trie = match &self.tokenizer {
            Some(tokenizer) => build_trie(raw, overrides, tokenizer),
            None => {
                log::warn!("Phrase list ignored: no tokenizer loaded");
                None
            }
        };
    }
}

impl ParakeetEngine {
    pub fn set_boost_list(&mut self, raw: &str, overrides: DefaultOverrides) {
        if let Some(model) = self.model.as_mut() {
            model.set_boost_list(raw, overrides);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::pipeline::pad_with_silence;
    use crate::engine::transcription_engine::TranscriptionEngine;
    use crate::engine::types::ParakeetInferenceParams;
    use std::path::Path;

    /// Decoding benchmark harness: transcribes every 16 kHz mono wav listed
    /// (one path per line) in PLUMED_BENCH_WAVS and prints one
    /// `HYP<TAB>path<TAB>text` line each (plus, with PLUMED_PRINT_PROBS=1,
    /// `PROBS<TAB>path<TAB>word:confidence ...`, each word's lowest token
    /// confidence; with PLUMED_PRINT_WORDS=1, `WORDS<TAB>path<TAB>start-end:word ...`,
    /// word times in seconds of the padded, stretched input).
    /// Optional boosting, combinable:
    /// PLUMED_BOOST_WORDS_FILE (dictionary words, one per line) and
    /// PLUMED_BOOST_LIST (a ParakeetWeb phrase list). PLUMED_BEAM_WIDTH sets
    /// the beam (default: the app's final transcription width, 1 is greedy).
    /// PLUMED_CONFUSION (a confusion_groups.jsonl) arms the second pass,
    /// PLUMED_CONFUSION_MARGIN overrides its margin. PLUMED_SPEED (e.g. 0.6)
    /// slows the audio down first, like the "slow down the audio" setting.
    /// Clips are padded with silence like the app does: unpadded, the model
    /// drifts into English (WER 50% instead of 18% on French medical clips).
    /// `PLUMED_MODEL_DIR=... PLUMED_BENCH_WAVS=... cargo test --release
    /// --lib phrase_boost::model::tests::bench_transcribe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_transcribe() {
        let env = |k: &str| std::env::var(k).ok();
        let read = |path: String| std::fs::read_to_string(path).expect("readable file");
        let tokenizer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../resources/tokenizer.json");
        let model_dir = env("PLUMED_MODEL_DIR").expect("PLUMED_MODEL_DIR");
        let mut engine =
            ParakeetEngine::load_int8(Path::new(&model_dir), Some(tokenizer)).expect("model");
        if let Some(path) = env("PLUMED_BOOST_WORDS_FILE") {
            let words: Vec<String> = read(path).lines().map(str::to_string).collect();
            engine.set_boost_words(&words);
        }
        if let Some(path) = env("PLUMED_BOOST_LIST") {
            engine.set_boost_list(&read(path), DefaultOverrides::default());
        }
        if let Some(path) = env("PLUMED_CONFUSION") {
            engine.set_confusion_groups(&read(path));
        }
        if let Some(margin) = env("PLUMED_CONFUSION_MARGIN") {
            engine.set_confusion_margin(margin.parse().expect("PLUMED_CONFUSION_MARGIN"));
        }
        let mut params = ParakeetInferenceParams::default();
        if let Some(width) = env("PLUMED_BEAM_WIDTH") {
            params.beam_width = width.parse().expect("PLUMED_BEAM_WIDTH");
        }
        let speed: f32 = env("PLUMED_SPEED").map_or(1.0, |s| s.parse().expect("PLUMED_SPEED"));
        let shorten = env("PLUMED_SHORTEN_PAUSES").is_some_and(|v| v == "1");
        let print_probs = env("PLUMED_PRINT_PROBS").is_some_and(|v| v == "1");
        let print_words = env("PLUMED_PRINT_WORDS").is_some_and(|v| v == "1");
        if print_words {
            params.timestamp_granularity = crate::engine::types::TimestampGranularity::Word;
        }
        let wavs = read(env("PLUMED_BENCH_WAVS").expect("PLUMED_BENCH_WAVS"));
        let start = std::time::Instant::now();
        for wav in wavs.lines() {
            let samples: Vec<f32> = hound::WavReader::open(wav)
                .expect("wav")
                .samples::<i16>()
                .map(|s| s.expect("sample") as f32 / 32768.0)
                .collect();
            let samples = match shorten {
                true => crate::audio::pause_shortening::shorten_pauses(&samples).0,
                false => samples,
            };
            let samples = crate::audio::time_stretch::time_stretch(&samples, speed);
            let result = engine
                .transcribe_samples(pad_with_silence(&samples, 16000), Some(params.clone()))
                .expect("transcribe");
            println!("HYP\t{}\t{}", wav, result.text);
            if print_probs {
                let words: Vec<String> = result
                    .word_confidences
                    .iter()
                    .map(|(w, c)| format!("{w}:{c:.3}"))
                    .collect();
                println!("PROBS\t{}\t{}", wav, words.join(" "));
            }
            if print_words {
                let words: Vec<String> = result
                    .segments
                    .iter()
                    .map(|s| format!("{:.2}-{:.2}:{}", s.start, s.end, s.text.trim()))
                    .collect();
                println!("WORDS\t{}\t{}", wav, words.join(" "));
            }
        }
        eprintln!("decoded in {:?}", start.elapsed());
    }
}
