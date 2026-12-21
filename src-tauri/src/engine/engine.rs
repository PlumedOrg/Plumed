use ndarray::{Array, Array1, Array2, ArrayD, ArrayView1, ArrayViewD, Axis, IxDyn};
use once_cell::sync::Lazy;
use ort::environment::Environment;
use ort::ep::CPU;
use ort::inputs;
use ort::session::builder::{AutoDevicePolicy, GraphOptimizationLevel};
use ort::session::Session;
use ort::value::TensorRef;
use regex::Regex;

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use super::boost_tree::{BiasCandidate, BoostTree};
use super::decoding_details::{DecodingDetails, GuardDetail};
use super::helpers::{load_tokenizer, tokenize_word_to_ids, word_variants};
use super::phrase_boost::{add_phrase_bonuses, BoostingTrie, NodeId};
use super::types::{DecoderState, ParakeetError, ParakeetModel, TimestampedResult};

/// Tokens, frame timestamps and raw-logit probabilities of one decoded
/// sequence, kept index-aligned by the decode loops.
pub(super) type DecodedSequence = (Vec<i32>, Vec<usize>, Vec<f32>);

const SUBSAMPLING_FACTOR: usize = 8;
const WINDOW_SIZE: f32 = 0.01;
/// Seconds of audio per encoder frame.
pub const FRAME_SECS: f32 = WINDOW_SIZE * SUBSAMPLING_FACTOR as f32;
const MAX_TOKENS_PER_STEP: usize = 10;

// Fusion weight bounds applied to boost scores before argmax. Alpha decays
// with dictionary size: more words means more first-tokens armed at the root,
// so we lower the volume to keep false positives down on large dictionaries.
const BOOST_ALPHA_MAX: f32 = 3.5;
const BOOST_ALPHA_MIN: f32 = 1.0;
// A dictionary token is only boosted when it already ranks within the top-K of
// the raw logits. In greedy decoding only near-misses are recoverable, so the
// gate stays tight at phrase start to avoid spurious dictionary insertions,
// then relaxes once the match is engaged (BOOST_DEEP_DEPTH tokens in): the
// prefix is strong evidence, and a continuation falling out of the tight gate
// would leave a broken boosted prefix in the output.
const BOOST_TOP_K: usize = 5;
const BOOST_TOP_K_DEEP: usize = 20;
const BOOST_DEEP_DEPTH: usize = 3;

// When boosting flips a long utterance into another language, its tokens
// diverge sharply from the unboosted decode. Above these bounds, fall back to
// the unboosted decode; short utterances are never guarded.
const GUARD_MIN_TOKENS: usize = 24;
const GUARD_DIVERGENCE: f32 = 0.35;

/// Normalized token-level edit distance between two decoded sequences, in
/// `[0, 1]`. 0 means identical, 1 means fully different.
fn token_divergence(a: &[i32], b: &[i32]) -> f32 {
    let n = a.len().max(b.len());
    if n == 0 {
        return 0.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, &x) in a.iter().enumerate() {
        let mut curr = vec![i + 1];
        for (j, &y) in b.iter().enumerate() {
            curr.push(
                (prev[j + 1] + 1)
                    .min(curr[j] + 1)
                    .min(prev[j] + usize::from(x != y)),
            );
        }
        prev = curr;
    }
    prev[b.len()] as f32 / n as f32
}

fn degressive_alpha(word_count: usize) -> f32 {
    (BOOST_ALPHA_MAX - (word_count as f32 / 5.0).log10()).clamp(BOOST_ALPHA_MIN, BOOST_ALPHA_MAX)
}

fn top_k_for_depth(depth: usize) -> usize {
    if depth >= BOOST_DEEP_DEPTH {
        BOOST_TOP_K_DEEP
    } else {
        BOOST_TOP_K
    }
}

fn in_top_k(logits: &[f32], token: usize, k: usize) -> bool {
    logits
        .get(token)
        .is_some_and(|&l| l >= top_k_threshold(logits, k))
}

// Value of the k-th largest logit. A token is within the top-K of the raw
// logits iff its logit is >= this threshold.
fn top_k_threshold(logits: &[f32], k: usize) -> f32 {
    if logits.is_empty() {
        return f32::NEG_INFINITY;
    }
    let mut buf = logits.to_vec();
    let k = k.min(buf.len());
    let (_, kth, _) = buf.select_nth_unstable_by(k - 1, |a, b| {
        b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal)
    });
    *kth
}

static DECODE_SPACE_RE: Lazy<Result<Regex, regex::Error>> =
    Lazy::new(|| Regex::new(r"\A\s|\s\B|(\s)\b"));

/// Joins decoded tokens into text, turning the SentencePiece word markers into spaces.
fn join_tokens(tokens: &[String]) -> String {
    let joined = tokens.join("");
    match &*DECODE_SPACE_RE {
        Ok(regex) => regex
            .replace_all(
                &joined,
                |caps: &regex::Captures| {
                    if caps.get(1).is_some() {
                        " "
                    } else {
                        ""
                    }
                },
            )
            .to_string(),
        Err(_) => joined, // Fallback if regex failed to compile
    }
}

/// Keeps only the words that start at or after `from_secs`. Plumed fork: drops
/// the context audio prepended to a short dictation.
fn words_from(result: &TimestampedResult, from_secs: f32) -> TimestampedResult {
    let start = result
        .tokens
        .iter()
        .zip(result.timestamps.iter())
        .position(|(token, &t)| t >= from_secs && token.starts_with(' '))
        .unwrap_or(result.tokens.len());
    let tokens = result.tokens[start..].to_vec();
    TimestampedResult {
        text: join_tokens(&tokens),
        timestamps: result.timestamps[start..].to_vec(),
        probs: result.probs.get(start..).unwrap_or_default().to_vec(),
        tokens,
    }
}

fn softmax_prob(logits: &[f32], token: usize) -> f32 {
    let target = match logits.get(token) {
        Some(&l) => l,
        None => return 0.0,
    };
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sum: f32 = logits.iter().map(|&l| (l - max).exp()).sum();
    if sum > 0.0 {
        ((target - max).exp() / sum).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn argmax_token(logits: &[f32], blank_idx: i32) -> i32 {
    logits
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(idx, _)| idx as i32)
        .unwrap_or(blank_idx)
}

/// Index of the maximum value (first on ties). Returns 0 on an empty slice.
pub(super) fn argmax_index(logits: &[f32]) -> usize {
    let mut best = 0;
    let mut best_val = f32::NEG_INFINITY;
    for (i, &v) in logits.iter().enumerate() {
        if v > best_val {
            best_val = v;
            best = i;
        }
    }
    best
}

static ORT_ENVIRONMENT: OnceLock<Environment> = OnceLock::new();

/// The one ONNX Runtime environment every session is built in, created on
/// first use. Telemetry is turned off explicitly: Microsoft's builds enable
/// it by default on Windows, and nothing may leave the machine.
fn ort_environment() -> Result<&'static Environment, ParakeetError> {
    if let Some(environment) = ORT_ENVIRONMENT.get() {
        return Ok(environment);
    }
    let environment = ort::init().with_telemetry(false).build()?;
    Ok(ORT_ENVIRONMENT.get_or_init(|| environment))
}

/// A CPU session with the settings every Plumed graph runs with (the speech
/// model and the Plumed fork's diarization model alike).
pub(crate) fn build_session(
    path: &Path,
    intra_threads: Option<usize>,
) -> Result<Session, ParakeetError> {
    let providers = vec![CPU::default().build()];
    let mut builder = Session::builder(ort_environment()?)?
        .with_config_entry("session.log_severity_level", "3")?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_auto_device(AutoDevicePolicy::PreferCPU)?
        .with_execution_providers(providers)?
        .with_memory_pattern(false)?
        .with_parallel_execution(false)?;

    if let Some(threads) = intra_threads {
        builder = builder
            .with_intra_threads(threads)?
            .with_inter_threads(threads)?;
    }

    Ok(builder.commit_from_file(path)?)
}

impl Drop for ParakeetModel {
    fn drop(&mut self) {
        log::debug!(
            "Dropping ParakeetModel with {} vocab tokens",
            self.vocab.len()
        );
    }
}

impl ParakeetModel {
    pub fn new<P: AsRef<Path>>(
        model_dir: P,
        quantized: bool,
        tokenizer_path: Option<&Path>,
    ) -> Result<Self, ParakeetError> {
        let encoder = Self::init_session(&model_dir, "encoder-model", None, quantized)?;
        let decoder_joint = Self::init_session(&model_dir, "decoder_joint-model", None, quantized)?;
        let preprocessor = Self::init_session(&model_dir, "nemo128", None, false)?;

        let (vocab, blank_idx) = Self::load_vocab(&model_dir)?;
        let vocab_size = vocab.len();

        log::trace!(
            "Loaded vocabulary with {} tokens, blank_idx={}",
            vocab_size,
            blank_idx
        );

        let tokenizer = load_tokenizer(tokenizer_path);

        Ok(Self {
            encoder,
            decoder_joint,
            preprocessor,
            vocab,
            blank_idx,
            vocab_size,
            tokenizer,
            boost_tree: None,
            boost_alpha: BOOST_ALPHA_MAX,
            boost_words: Vec::new(),
            phrase_trie: None,
            confusion: None,
            record_details: false,
            details: None,
        })
    }

    /// Rebuild the phrase-boosting automaton from the user dictionary words.
    /// Each word is expanded into casing/accent variants (see `word_variants`),
    /// every tokenizable variant becoming an independent boosted phrase.
    /// Variants that cannot be tokenized are skipped; an empty result clears it.
    /// No-op when the word set is unchanged (sync runs before every
    /// transcription, including each streaming chunk).
    pub fn set_boost_words(&mut self, words: &[String]) {
        let mut sorted = words.to_vec();
        sorted.sort();
        if sorted == self.boost_words {
            return;
        }
        self.boost_words = sorted;

        let tokenizer = match self.tokenizer.as_ref() {
            Some(tokenizer) => tokenizer,
            None => {
                self.boost_tree = None;
                return;
            }
        };
        let mut phrases: Vec<Vec<i32>> = Vec::new();
        for word in words {
            let variants = word_variants(word);
            let mut tokenized: Vec<(String, Vec<i32>)> = Vec::new();
            for variant in variants {
                if let Some(ids) = tokenize_word_to_ids(tokenizer, &variant) {
                    tokenized.push((variant, ids));
                }
            }
            if log::log_enabled!(log::Level::Trace) {
                let detail: Vec<(&str, Vec<&str>)> = tokenized
                    .iter()
                    .map(|(v, ids)| {
                        (
                            v.as_str(),
                            ids.iter().map(|&id| self.token_str(id)).collect(),
                        )
                    })
                    .collect();
                log::trace!("Boost word {:?} -> variants {:?}", word, detail);
            }
            phrases.extend(tokenized.into_iter().map(|(_, ids)| ids));
        }

        // Alpha is driven by the dictionary size, not the variant count: more
        // variants per word must not lower the boost volume.
        self.boost_tree = if phrases.is_empty() {
            None
        } else {
            self.boost_alpha = degressive_alpha(words.len());
            log::debug!(
                "Phrase boosting active for {} word(s), {} phrase(s), alpha={}",
                words.len(),
                phrases.len(),
                self.boost_alpha
            );
            Some(BoostTree::new(&phrases))
        };
    }

    fn token_str(&self, id: i32) -> &str {
        self.vocab
            .get(id as usize)
            .map(String::as_str)
            .unwrap_or("?")
    }

    // Diagnostic only: one compact line per emitted token listing the 5
    // best-ranked dictionary candidates and their raw rank (* = boosted, i.e.
    // within the top-K gate), to see where a word's tokens really stand.
    fn log_boost_step(&self, logits: &[f32], candidates: &[BiasCandidate], emitted: i32) {
        let rank_of = |tok: i32| {
            let raw = logits
                .get(tok as usize)
                .copied()
                .unwrap_or(f32::NEG_INFINITY);
            logits.iter().filter(|&&l| l > raw).count()
        };
        let mut ranked: Vec<(i32, usize, usize)> = candidates
            .iter()
            .map(|c| (c.token, rank_of(c.token), c.depth))
            .collect();
        ranked.sort_by_key(|&(_, rank, _)| rank);
        let shown: Vec<String> = ranked
            .iter()
            .take(5)
            .map(|&(tok, rank, depth)| {
                let mark = if in_top_k(logits, tok as usize, top_k_for_depth(depth)) {
                    "*"
                } else {
                    ""
                };
                format!("{:?}#{}{}", self.token_str(tok), rank, mark)
            })
            .collect();
        log::trace!(
            "boost: out={:?} | cand {}",
            self.token_str(emitted),
            shown.join(" ")
        );
    }

    fn init_session<P: AsRef<Path>>(
        model_dir: P,
        model_name: &str,
        intra_threads: Option<usize>,
        try_quantized: bool,
    ) -> Result<Session, ParakeetError> {
        // Try quantized version first if requested, fallback to regular version
        let model_filename = if try_quantized {
            let quantized_name = format!("{}.int8.onnx", model_name);
            let quantized_path = model_dir.as_ref().join(&quantized_name);
            if quantized_path.exists() {
                log::trace!("Loading quantized model from {}...", quantized_name);
                quantized_name
            } else {
                let regular_name = format!("{}.onnx", model_name);
                log::trace!(
                    "Quantized model not found, loading regular model from {}...",
                    regular_name
                );
                regular_name
            }
        } else {
            let regular_name = format!("{}.onnx", model_name);
            log::trace!("Loading model from {}...", regular_name);
            regular_name
        };

        let session = build_session(&model_dir.as_ref().join(&model_filename), intra_threads)?;

        for input in session.inputs() {
            log::trace!(
                "Model '{}' input: name={}, type={:?}",
                model_filename,
                input.name(),
                input.dtype()
            );
        }

        Ok(session)
    }

    fn load_vocab<P: AsRef<Path>>(model_dir: P) -> Result<(Vec<String>, i32), ParakeetError> {
        let vocab_path = model_dir.as_ref().join("vocab.txt");
        let content = fs::read_to_string(vocab_path)?;

        let mut max_id = 0;
        let mut tokens_with_ids: Vec<(String, usize)> = Vec::new();
        let mut blank_idx: Option<usize> = None;

        for line in content.lines() {
            let parts: Vec<&str> = line.trim_end().split(' ').collect();
            if parts.len() >= 2 {
                let token = parts[0].to_string();
                if let Ok(id) = parts[1].parse::<usize>() {
                    if token == "<blk>" {
                        blank_idx = Some(id);
                    }
                    tokens_with_ids.push((token, id));
                    max_id = max_id.max(id);
                }
            }
        }

        // Create vocab vector with \u2581 replaced with space
        let mut vocab = vec![String::new(); max_id + 1];
        for (token, id) in tokens_with_ids {
            vocab[id] = match token.as_str() {
                "<unk>" => String::new(),
                _ => token.replace('\u{2581}', " "),
            };
        }

        let blank_idx = blank_idx.ok_or_else(|| {
            ParakeetError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Missing <blk> token in vocabulary",
            ))
        })? as i32;

        Ok((vocab, blank_idx))
    }

    pub fn preprocess(
        &mut self,
        waveforms: &ArrayViewD<f32>,
        waveforms_lens: &ArrayViewD<i64>,
    ) -> Result<(ArrayD<f32>, ArrayD<i64>), ParakeetError> {
        log::trace!("Running preprocessor inference...");
        let inputs = inputs![
            "waveforms" => TensorRef::from_array_view(waveforms.view())?,
            "waveforms_lens" => TensorRef::from_array_view(waveforms_lens.view())?,
        ];
        let outputs = self.preprocessor.run(inputs)?;

        let features = outputs
            .get("features")
            .ok_or_else(|| ParakeetError::OutputNotFound("features".to_string()))?
            .try_extract_array()?;
        let features_lens = outputs
            .get("features_lens")
            .ok_or_else(|| ParakeetError::OutputNotFound("features_lens".to_string()))?
            .try_extract_array()?;

        Ok((features.to_owned(), features_lens.to_owned()))
    }

    pub fn encode(
        &mut self,
        audio_signal: &ArrayViewD<f32>,
        length: &ArrayViewD<i64>,
    ) -> Result<(ArrayD<f32>, ArrayD<i64>), ParakeetError> {
        log::trace!("Running encoder inference...");
        let inputs = inputs![
            "audio_signal" => TensorRef::from_array_view(audio_signal.view())?,
            "length" => TensorRef::from_array_view(length.view())?,
        ];
        let outputs = self.encoder.run(inputs)?;

        let encoder_output = outputs
            .get("outputs")
            .ok_or_else(|| ParakeetError::OutputNotFound("outputs".to_string()))?
            .try_extract_array()?;
        let encoded_lengths = outputs
            .get("encoded_lengths")
            .ok_or_else(|| ParakeetError::OutputNotFound("encoded_lengths".to_string()))?
            .try_extract_array()?;

        let encoder_output = encoder_output.permuted_axes(IxDyn(&[0, 2, 1]));

        Ok((encoder_output.to_owned(), encoded_lengths.to_owned()))
    }

    pub fn create_decoder_state(&self) -> Result<DecoderState, ParakeetError> {
        // Get input shapes from decoder model
        let inputs = self.decoder_joint.inputs();

        let state1_shape = inputs
            .iter()
            .find(|input| input.name() == "input_states_1")
            .ok_or_else(|| ParakeetError::InputNotFound("input_states_1".to_string()))?
            .dtype()
            .tensor_shape()
            .ok_or_else(|| ParakeetError::TensorShape("input_states_1".to_string()))?;

        let state2_shape = inputs
            .iter()
            .find(|input| input.name() == "input_states_2")
            .ok_or_else(|| ParakeetError::InputNotFound("input_states_2".to_string()))?
            .dtype()
            .tensor_shape()
            .ok_or_else(|| ParakeetError::TensorShape("input_states_2".to_string()))?;

        // Create zero states with batch_size=1
        // Shape is [2, -1, 640] so we use [2, 1, 640] for batch_size=1
        let state1 = Array::zeros((
            state1_shape[0] as usize,
            1, // batch_size = 1
            state1_shape[2] as usize,
        ));

        let state2 = Array::zeros((
            state2_shape[0] as usize,
            1, // batch_size = 1
            state2_shape[2] as usize,
        ));

        Ok((state1, state2))
    }

    /// One decoder + joint step (batch of 1). `encoder_out` is one encoder
    /// frame `[D]`; returns the joint row `[vocab (+ durations)]` and the new
    /// decoder state.
    pub fn decode_step(
        &mut self,
        prev_tokens: &[i32],
        prev_state: &DecoderState,
        encoder_out: &ArrayViewD<f32>, // [D]
    ) -> Result<(ArrayD<f32>, DecoderState), ParakeetError> {
        // Get last token or blank_idx if empty
        let target_token = prev_tokens.last().copied().unwrap_or(self.blank_idx);
        let frame = encoder_out.view().into_dimensionality::<ndarray::Ix1>()?;
        let (row, state) = self
            .decode_steps(&frame, &[(target_token, prev_state)])?
            .pop()
            .ok_or_else(|| ParakeetError::OutputNotFound("outputs".to_string()))?;
        Ok((ArrayD::from_shape_vec(IxDyn(&[row.len()]), row)?, state))
    }

    /// One decoder + joint step for several rows on the same encoder frame
    /// `[D]`, in a single ONNX run (like ParakeetWeb's
    /// `_runCombinedStepBatch`). Each row is (last token, decoder state);
    /// returns, per row, its joint row and new decoder state. Example: 5 beam
    /// hypotheses give encoder_outputs [5, D, 1], targets [5, 1] and states
    /// [2, 5, 640], one run instead of five.
    pub(super) fn decode_steps(
        &mut self,
        encoder_frame: &ArrayView1<f32>,
        rows: &[(i32, &DecoderState)],
    ) -> Result<Vec<(Vec<f32>, DecoderState)>, ParakeetError> {
        log::trace!("Running decoder inference on {} rows...", rows.len());
        let batch = rows.len();
        let dim = encoder_frame.len();

        // Python: encoder_out[None, :, None], repeated per row -> [B, D, 1]
        let encoder_outputs = encoder_frame
            .broadcast((batch, dim))
            .ok_or_else(|| ParakeetError::TensorShape("encoder_outputs".to_string()))?
            .to_owned()
            .insert_axis(Axis(2));
        let targets = Array2::from_shape_vec((batch, 1), rows.iter().map(|r| r.0).collect())?;
        let target_length = Array1::from_elem(batch, 1);
        let states1: Vec<_> = rows.iter().map(|r| r.1 .0.view()).collect();
        let states2: Vec<_> = rows.iter().map(|r| r.1 .1.view()).collect();
        // ONNX tensors need C-contiguous data; a batched concatenate (or the
        // broadcast above) is not guaranteed to produce it.
        let states1 = ndarray::concatenate(Axis(1), &states1)?
            .as_standard_layout()
            .into_owned();
        let states2 = ndarray::concatenate(Axis(1), &states2)?
            .as_standard_layout()
            .into_owned();
        let encoder_outputs = encoder_outputs.as_standard_layout().into_owned();

        let inputs = inputs![
            "encoder_outputs" => TensorRef::from_array_view(encoder_outputs.view())?,
            "targets" => TensorRef::from_array_view(targets.view())?,
            "target_length" => TensorRef::from_array_view(target_length.view())?,
            "input_states_1" => TensorRef::from_array_view(states1.view())?,
            "input_states_2" => TensorRef::from_array_view(states2.view())?,
        ];

        let outputs = self.decoder_joint.run(inputs)?;

        let logits = outputs
            .get("outputs")
            .ok_or_else(|| ParakeetError::OutputNotFound("outputs".to_string()))?
            .try_extract_array::<f32>()?;
        log::trace!(
            "Logits shape: {:?}, vocab_size: {}",
            logits.shape(),
            self.vocab_size
        );
        let state1 = outputs
            .get("output_states_1")
            .ok_or_else(|| ParakeetError::OutputNotFound("output_states_1".to_string()))?
            .try_extract_array::<f32>()?
            .into_dimensionality::<ndarray::Ix3>()?;
        let state2 = outputs
            .get("output_states_2")
            .ok_or_else(|| ParakeetError::OutputNotFound("output_states_2".to_string()))?
            .try_extract_array::<f32>()?
            .into_dimensionality::<ndarray::Ix3>()?;

        // Row b of the batch axis (0 for the logits, 1 for the states).
        let row_state = |state: &ndarray::ArrayView3<f32>, b: usize| {
            state.index_axis(Axis(1), b).insert_axis(Axis(1)).to_owned()
        };
        Ok(logits
            .outer_iter()
            .enumerate()
            .map(|(b, row)| {
                (
                    row.iter().copied().collect(),
                    (row_state(&state1, b), row_state(&state2, b)),
                )
            })
            .collect())
    }

    pub fn recognize_batch(
        &mut self,
        waveforms: &ArrayViewD<f32>,
        waveforms_len: &ArrayViewD<i64>,
        beam_width: usize,
    ) -> Result<Vec<TimestampedResult>, ParakeetError> {
        // Preprocess and encode
        let (features, features_lens) = self.preprocess(waveforms, waveforms_len)?;
        let (encoder_out, encoder_out_lens) =
            self.encode(&features.view(), &features_lens.view())?;

        // Decode for each batch item
        let mut results = Vec::new();
        for (encodings, &encodings_len) in encoder_out.outer_iter().zip(encoder_out_lens.iter()) {
            let encodings_len = encodings_len as usize;
            let boosted = self.boost_tree.is_some() || self.phrase_trie.is_some();
            self.details = (self.record_details && beam_width > 1)
                .then(|| DecodingDetails::new(beam_width, boosted));
            let mut sequence =
                self.decode_sequence(&encodings.view(), encodings_len, beam_width)?;
            // Final transcriptions only: the preview is greedy.
            if beam_width > 1 {
                sequence = self.rescore_confusions(&encodings.view(), encodings_len, sequence)?;
            }
            if let Some(details) = self.details.as_mut() {
                details.resolve_pieces(&self.vocab);
            }
            let (tokens, timestamps, probs) = sequence;
            let result = self.decode_tokens(tokens, timestamps, probs);
            results.push(result);
        }

        Ok(results)
    }

    fn decode_sequence(
        &mut self,
        encodings: &ArrayViewD<f32>, // [time_steps, 1024]
        encodings_len: usize,
        beam_width: usize,
    ) -> Result<DecodedSequence, ParakeetError> {
        // Logit boosting only runs when a boost tree is active. With no boost
        // tree the greedy path must stay bit-exact (default path, streaming),
        // so it lives in its own function with no boost code on it.
        if self.boost_tree.is_some() || self.phrase_trie.is_some() {
            let boosted = self.decode_sequence_boosted(encodings, encodings_len, beam_width)?;
            // Encoder already ran: replay the light greedy decode and use it
            // when the boost diverged too far (flipped language). A genuine
            // other-language utterance decodes the same both ways, so it stays.
            // A boosted beam is also checked against unboosted GREEDY, not
            // unboosted beam: greedy needs several times fewer joint steps,
            // and unboosted beam and greedy differ by a few percent
            // of tokens, far below GUARD_DIVERGENCE, so only a boost-induced
            // flip still crosses it. The rare fallback then reruns unboosted
            // at the requested width.
            if boosted.0.len() >= GUARD_MIN_TOKENS {
                let greedy = self.decode_sequence_greedy(encodings, encodings_len)?;
                let divergence = token_divergence(&boosted.0, &greedy.0);
                if let Some(details) = self.details.as_mut() {
                    details.guard = Some(GuardDetail {
                        divergence,
                        threshold: GUARD_DIVERGENCE,
                        fell_back: divergence > GUARD_DIVERGENCE,
                    });
                }
                if divergence > GUARD_DIVERGENCE {
                    log::debug!(
                        "boost guard: token divergence {:.2} over {} tokens, using unboosted decode",
                        divergence,
                        boosted.0.len()
                    );
                    return match beam_width {
                        0 | 1 => Ok(greedy),
                        width => self.decode_sequence_unboosted(encodings, encodings_len, width),
                    };
                }
            }
            Ok(boosted)
        } else {
            self.decode_sequence_unboosted(encodings, encodings_len, beam_width)
        }
    }

    fn decode_sequence_unboosted(
        &mut self,
        encodings: &ArrayViewD<f32>,
        encodings_len: usize,
        beam_width: usize,
    ) -> Result<DecodedSequence, ParakeetError> {
        match beam_width {
            0 | 1 => self.decode_sequence_greedy(encodings, encodings_len),
            width => self.decode_sequence_beam(encodings, encodings_len, width, None, None),
        }
    }

    // Pure greedy TDT decode, no boosting. Bit-exact reference path.
    fn decode_sequence_greedy(
        &mut self,
        encodings: &ArrayViewD<f32>,
        encodings_len: usize,
    ) -> Result<DecodedSequence, ParakeetError> {
        let mut prev_state = self.create_decoder_state()?;
        let mut tokens = Vec::new();
        let mut timestamps = Vec::new();
        let mut token_probs = Vec::new();

        let mut t = 0;
        let mut emitted_tokens = 0;

        while t < encodings_len {
            let encoder_step = encodings.slice(ndarray::s![t, ..]);
            let encoder_step_dyn = encoder_step.to_owned().into_dyn();
            let (probs, new_state) =
                self.decode_step(&tokens, &prev_state, &encoder_step_dyn.view())?;

            let (vocab_logits, dur_logits) = Self::tdt_logits(&probs, self.vocab_size)?;
            let token = argmax_token(vocab_logits, self.blank_idx);

            if token != self.blank_idx {
                token_probs.push(softmax_prob(vocab_logits, token as usize));
                prev_state = new_state;
                tokens.push(token);
                timestamps.push(t);
                emitted_tokens += 1;
            }

            let duration = argmax_index(dur_logits);
            if duration > 0 {
                t += duration;
                emitted_tokens = 0;
            } else if token == self.blank_idx || emitted_tokens == MAX_TOKENS_PER_STEP {
                t += 1;
                emitted_tokens = 0;
            }
        }

        Ok((tokens, timestamps, token_probs))
    }

    // Split a (possibly TDT) decoder output into (vocab_logits, duration_logits);
    // the duration slice is empty for a plain RNN-T joint.
    pub(super) fn tdt_logits(
        probs: &ArrayD<f32>,
        vocab_size: usize,
    ) -> Result<(&[f32], &[f32]), ParakeetError> {
        let slice = probs.as_slice().ok_or_else(|| {
            ParakeetError::Shape(ndarray::ShapeError::from_kind(
                ndarray::ErrorKind::IncompatibleShape,
            ))
        })?;
        Ok(Self::split_joint_row(slice, vocab_size))
    }

    /// `tdt_logits` on a joint row already in a slice.
    pub(super) fn split_joint_row(row: &[f32], vocab_size: usize) -> (&[f32], &[f32]) {
        match row.len() > vocab_size {
            true => row.split_at(vocab_size),
            false => (row, &[][..]),
        }
    }

    // Greedy decode with dictionary logit boosting. At each frame the boost
    // tree biases the expected dictionary tokens on the non-blank logits (gated
    // by the top-K guard) before the argmax; the boost state advances along the
    // trie with every emitted token. One decode_step per frame, no parallel
    // hypotheses.
    fn decode_sequence_boosted(
        &mut self,
        encodings: &ArrayViewD<f32>,
        encodings_len: usize,
        beam_width: usize,
    ) -> Result<DecodedSequence, ParakeetError> {
        let tree = self.boost_tree.take();
        let trie = self.phrase_trie.take();
        let result = match beam_width {
            0 | 1 => {
                self.run_boosted_decode(encodings, encodings_len, tree.as_ref(), trie.as_ref())
            }
            width => self.decode_sequence_beam(
                encodings,
                encodings_len,
                width,
                tree.as_ref(),
                trie.as_ref(),
            ),
        };
        self.boost_tree = tree;
        self.phrase_trie = trie;
        result
    }

    fn run_boosted_decode(
        &mut self,
        encodings: &ArrayViewD<f32>,
        encodings_len: usize,
        tree: Option<&BoostTree>,
        trie: Option<&BoostingTrie>,
    ) -> Result<DecodedSequence, ParakeetError> {
        let mut prev_state = self.create_decoder_state()?;
        let mut tokens: Vec<i32> = Vec::new();
        let mut timestamps: Vec<usize> = Vec::new();
        let mut token_probs: Vec<f32> = Vec::new();

        let mut t = 0;
        let mut emitted_tokens = 0;
        let mut boost_state = tree.map_or(0, BoostTree::root);
        let mut active = trie.map_or_else(Vec::new, BoostingTrie::start);

        while t < encodings_len {
            let encoder_step = encodings.slice(ndarray::s![t, ..]);
            let encoder_step_dyn = encoder_step.to_owned().into_dyn();

            let (probs, new_state) =
                self.decode_step(&tokens, &prev_state, &encoder_step_dyn.view())?;
            let (vocab_logits, dur_logits) = Self::tdt_logits(&probs, self.vocab_size)?;

            let candidates = tree.map_or_else(Vec::new, |tree| tree.bias(boost_state));
            let boosted = self.boosted_logits(vocab_logits, &candidates, trie, &active);
            let token = argmax_token(&boosted, self.blank_idx);
            if log::log_enabled!(log::Level::Trace)
                && token != self.blank_idx
                && !candidates.is_empty()
            {
                self.log_boost_step(vocab_logits, &candidates, token);
            }

            if token != self.blank_idx {
                // Confidence from the raw logits, not the boosted ones, so
                // boosted tokens stay correctable downstream.
                token_probs.push(softmax_prob(vocab_logits, token as usize));
                prev_state = new_state;
                tokens.push(token);
                timestamps.push(t);
                emitted_tokens += 1;
                if let Some(tree) = tree {
                    boost_state = tree.advance(boost_state, token);
                }
                if let Some(trie) = trie {
                    active = trie.advance(&active, token);
                }
            }

            let duration = argmax_index(dur_logits);
            if duration > 0 {
                t += duration;
                emitted_tokens = 0;
            } else if token == self.blank_idx || emitted_tokens == MAX_TOKENS_PER_STEP {
                t += 1;
                emitted_tokens = 0;
            }
        }

        Ok((tokens, timestamps, token_probs))
    }

    /// `vocab_logits` plus both boosts: the dictionary tree's `candidates`
    /// (gated by the top-K guard, scaled by `boost_alpha`), then the phrase
    /// trie's bonuses for the `active` set. Shared by the greedy and beam
    /// decoders, so both boost a hypothesis exactly the same way.
    pub(super) fn boosted_logits(
        &self,
        vocab_logits: &[f32],
        candidates: &[BiasCandidate],
        trie: Option<&BoostingTrie>,
        active: &[NodeId],
    ) -> Vec<f32> {
        let mut boosted = vocab_logits.to_vec();
        if !candidates.is_empty() {
            let tight = top_k_threshold(vocab_logits, BOOST_TOP_K);
            let deep = top_k_threshold(vocab_logits, BOOST_TOP_K_DEEP);
            for cand in candidates {
                let idx = cand.token as usize;
                let threshold = if top_k_for_depth(cand.depth) == BOOST_TOP_K_DEEP {
                    deep
                } else {
                    tight
                };
                if cand.token != self.blank_idx
                    && idx < boosted.len()
                    && vocab_logits[idx] >= threshold
                {
                    boosted[idx] += self.boost_alpha * cand.score;
                }
            }
        }
        if let Some(trie) = trie {
            add_phrase_bonuses(trie, vocab_logits, active, self.blank_idx, &mut boosted);
        }
        boosted
    }

    fn decode_tokens(
        &self,
        ids: Vec<i32>,
        timestamps: Vec<usize>,
        probs: Vec<f32>,
    ) -> TimestampedResult {
        // tokens and kept_probs go through the same filter to stay aligned.
        let mut tokens: Vec<String> = Vec::with_capacity(ids.len());
        let mut kept_probs: Vec<f32> = Vec::with_capacity(ids.len());
        for (i, &id) in ids.iter().enumerate() {
            let idx = id as usize;
            if idx < self.vocab.len() {
                tokens.push(self.vocab[idx].clone());
                kept_probs.push(probs.get(i).copied().unwrap_or(1.0));
            }
        }

        let text = join_tokens(&tokens);

        let float_timestamps: Vec<f32> = timestamps
            .iter()
            .map(|&t| WINDOW_SIZE * SUBSAMPLING_FACTOR as f32 * t as f32)
            .collect();

        TimestampedResult {
            text,
            timestamps: float_timestamps,
            tokens,
            probs: kept_probs,
        }
    }

    /// Transcribe `samples` with a beam of `beam_width` hypotheses (1: greedy).
    pub fn transcribe_samples(
        &mut self,
        samples: Vec<f32>,
        beam_width: usize,
    ) -> Result<TimestampedResult, ParakeetError> {
        let batch_size = 1;
        let samples_len = samples.len();

        // Create waveforms array [batch_size, samples_len]
        let waveforms = Array2::from_shape_vec((batch_size, samples_len), samples)?.into_dyn();

        // Create waveforms_lens array [batch_size] with the actual length
        let waveforms_lens = Array1::from_vec(vec![samples_len as i64]).into_dyn();

        // Run recognition to get detailed results
        let results =
            self.recognize_batch(&waveforms.view(), &waveforms_lens.view(), beam_width)?;

        // Extract the first (and only) result
        let timestamped_result = results.into_iter().next().ok_or_else(|| {
            ParakeetError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "No transcription result returned",
            ))
        })?;

        Ok(timestamped_result)
    }
}

// TranscriptionEngine trait implementation
use super::beam::DEFAULT_BEAM_WIDTH;
use super::helpers::convert_timestamps;
use super::transcription_engine::{TranscriptionEngine, TranscriptionResult};
use super::types::{
    ParakeetEngine, ParakeetInferenceParams, ParakeetModelParams, QuantizationType,
    TimestampGranularity,
};
use std::path::Path as StdPath;

impl ParakeetEngine {
    pub fn set_boost_words(&mut self, words: &[String]) {
        if let Some(model) = self.model.as_mut() {
            model.set_boost_words(words);
        }
    }

    /// Load an int8 engine with the given bundled tokenizer in one call.
    pub fn load_int8(
        model_path: &StdPath,
        tokenizer_path: Option<std::path::PathBuf>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut params = ParakeetModelParams::int8();
        params.tokenizer_path = tokenizer_path;
        let mut engine = ParakeetEngine::new();
        engine.load_model_with_params(model_path, params)?;
        Ok(engine)
    }

    /// Transcribes `samples` and returns only the words starting at or after `from_secs`.
    pub fn transcribe_samples_from(
        &mut self,
        samples: Vec<f32>,
        from_secs: f32,
    ) -> Result<TranscriptionResult, Box<dyn std::error::Error>> {
        let full = self
            .loaded_model()?
            .transcribe_samples(samples, DEFAULT_BEAM_WIDTH)?;
        Ok(to_transcription_result(
            &words_from(&full, from_secs),
            TimestampGranularity::Token,
        ))
    }

    /// Records the decoding details of the next final transcriptions (Plumed).
    pub fn record_decoding_details(&mut self, on: bool) {
        if let Some(model) = self.model.as_mut() {
            model.record_details = on;
            if !on {
                model.details = None;
            }
        }
    }

    /// Details of the last final transcription, when recorded.
    pub fn take_decoding_details(&mut self) -> Option<DecodingDetails> {
        self.model.as_mut().and_then(|model| model.details.take())
    }

    fn loaded_model(&mut self) -> Result<&mut ParakeetModel, Box<dyn std::error::Error>> {
        Ok(self
            .model
            .as_mut()
            .ok_or("Model not loaded. Call load_model_with_params() first.")?)
    }
}

fn to_transcription_result(
    result: &TimestampedResult,
    granularity: TimestampGranularity,
) -> TranscriptionResult {
    TranscriptionResult {
        word_confidences: super::helpers::word_confidences(result),
        text: result.text.clone(),
        segments: convert_timestamps(result, granularity),
    }
}

impl TranscriptionEngine for ParakeetEngine {
    type InferenceParams = ParakeetInferenceParams;
    type ModelParams = ParakeetModelParams;

    fn load_model_with_params(
        &mut self,
        model_path: &StdPath,
        params: Self::ModelParams,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let quantized = match params.quantization {
            QuantizationType::FP32 => false,
            QuantizationType::Int8 => true,
        };
        let model = ParakeetModel::new(model_path, quantized, params.tokenizer_path.as_deref())?;

        self.model = Some(model);
        self.loaded_model_path = Some(model_path.to_path_buf());
        Ok(())
    }

    fn transcribe_samples(
        &mut self,
        samples: Vec<f32>,
        params: Option<Self::InferenceParams>,
    ) -> Result<TranscriptionResult, Box<dyn std::error::Error>> {
        let params = params.unwrap_or_default();
        let timestamped_result = self
            .loaded_model()?
            .transcribe_samples(samples, params.beam_width)?;
        Ok(to_transcription_result(
            &timestamped_result,
            params.timestamp_granularity,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timestamped(tokens: &[(&str, f32)]) -> TimestampedResult {
        let tokens_only: Vec<String> = tokens.iter().map(|(t, _)| t.to_string()).collect();
        TimestampedResult {
            text: join_tokens(&tokens_only),
            timestamps: tokens.iter().map(|(_, t)| *t).collect(),
            probs: vec![0.9; tokens.len()],
            tokens: tokens_only,
        }
    }

    #[test]
    fn words_from_drops_context_words_before_the_cut() {
        // "on augmente le Lamictal." in the context, then "Dépakote" after the gap
        let full = timestamped(&[
            (" on", 0.3),
            (" augmente", 0.6),
            (" le", 1.0),
            (" Lam", 1.2),
            ("ictal", 1.3),
            (".", 1.5),
            (" Dé", 12.0),
            ("pa", 12.1),
            ("kote", 12.2),
        ]);
        let tail = words_from(&full, 11.0);
        assert_eq!(tail.text, "Dépakote");
        assert_eq!(tail.tokens.len(), 3);
        assert_eq!(tail.probs.len(), 3);
    }

    #[test]
    fn words_from_skips_trailing_punctuation_and_word_pieces_after_the_cut() {
        // A context-sentence period emitted late must not lead the kept text
        let full = timestamped(&[(" fin", 1.0), (".", 11.2), (" oui", 12.0)]);
        assert_eq!(words_from(&full, 11.0).text, "oui");
    }

    #[test]
    fn words_from_returns_empty_when_nothing_follows_the_cut() {
        let full = timestamped(&[(" fin", 1.0)]);
        let tail = words_from(&full, 11.0);
        assert!(tail.text.is_empty());
        assert!(tail.tokens.is_empty());
    }

    #[test]
    fn degressive_alpha_decays_with_word_count() {
        assert_eq!(degressive_alpha(5), 3.5);
        assert_eq!(degressive_alpha(50), 2.5);
        assert_eq!(degressive_alpha(500), 1.5);
        assert_eq!(degressive_alpha(50000), 1.0);
    }

    #[test]
    fn degressive_alpha_is_clamped_at_both_ends() {
        assert_eq!(degressive_alpha(1), 3.5);
        assert_eq!(degressive_alpha(5000), 1.0);
    }

    #[test]
    fn in_top_k_accepts_ranked_token_and_rejects_outranked() {
        let logits = [0.1, 5.0, 2.0, 3.0];
        assert!(in_top_k(&logits, 1, 1));
        assert!(in_top_k(&logits, 3, 2));
        assert!(!in_top_k(&logits, 0, 3));
    }

    #[test]
    fn top_k_relaxes_once_match_is_engaged() {
        assert_eq!(top_k_for_depth(1), BOOST_TOP_K);
        assert_eq!(top_k_for_depth(2), BOOST_TOP_K);
        assert_eq!(top_k_for_depth(BOOST_DEEP_DEPTH), BOOST_TOP_K_DEEP);
        assert_eq!(top_k_for_depth(10), BOOST_TOP_K_DEEP);
    }

    #[test]
    fn load_vocab_maps_unk_to_empty_text() {
        let model_dir = std::env::temp_dir().join(format!(
            "murmure-vocab-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&model_dir).expect("create the test model dir");
        fs::write(
            model_dir.join("vocab.txt"),
            "<unk> 0\n\u{2581}hello 1\n<blk> 2\n",
        )
        .expect("write the test vocab");

        let (vocab, blank_idx) = ParakeetModel::load_vocab(&model_dir).expect("load the vocab");
        let _ = fs::remove_dir_all(&model_dir);

        assert_eq!(vocab, vec!["", " hello", "<blk>"]);
        assert_eq!(blank_idx, 2);
    }
}
