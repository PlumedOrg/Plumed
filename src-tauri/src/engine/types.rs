use ndarray::Array3;
use ort::session::builder::SessionBuilder;
use ort::session::Session;
use serde::{Deserialize, Serialize};
use tokenizers::Tokenizer;

use super::beam::DEFAULT_BEAM_WIDTH;
use super::boost_tree::BoostTree;
use super::phrase_boost::BoostingTrie;

pub type DecoderState = (Array3<f32>, Array3<f32>);

#[derive(Debug, Clone)]
pub struct TimestampedResult {
    pub text: String,
    pub timestamps: Vec<f32>,
    pub tokens: Vec<String>,
    /// Softmax probability of each emitted token over the raw (unboosted)
    /// vocab logits, aligned with `tokens`.
    pub probs: Vec<f32>,
}

#[derive(thiserror::Error, Debug)]
pub enum ParakeetError {
    #[error("ORT error")]
    Ort(#[from] ort::Error),
    #[error("I/O error")]
    Io(#[from] std::io::Error),
    #[error("ndarray shape error")]
    Shape(#[from] ndarray::ShapeError),
    #[error("Model input not found: {0}")]
    InputNotFound(String),
    #[error("Model output not found: {0}")]
    OutputNotFound(String),
    #[error("Failed to get tensor shape for input: {0}")]
    TensorShape(String),
}

/// Session builder calls fail with an error that can give the builder back;
/// the engine never retries, so it keeps only the message.
impl From<ort::Error<SessionBuilder>> for ParakeetError {
    fn from(error: ort::Error<SessionBuilder>) -> Self {
        Self::Ort(error.into())
    }
}

pub struct ParakeetModel {
    pub encoder: Session,
    pub decoder_joint: Session,
    pub preprocessor: Session,
    pub vocab: Vec<String>,
    pub blank_idx: i32,
    pub vocab_size: usize,
    pub tokenizer: Option<Tokenizer>,
    pub boost_tree: Option<BoostTree>,
    pub boost_alpha: f32,
    /// Sorted word list the current boost tree was built from, to skip
    /// rebuilding when the dictionary has not changed between transcriptions.
    pub boost_words: Vec<String>,
    /// Phrase list trie (Plumed), boosted on top of the dictionary.
    pub phrase_trie: Option<BoostingTrie>,
    /// Confusion groups of the second pass (Plumed), see `confusion.rs`.
    pub confusion: Option<super::confusion::ConfusionGroups>,
    /// Record the decoding details of beam decodes (Plumed, setting
    /// `decoding_details`), see `decoding_details.rs`.
    pub record_details: bool,
    /// Details of the last beam decode while `record_details` is on.
    pub details: Option<super::decoding_details::DecodingDetails>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub text: String,
    pub token_id: Option<usize>,
    pub t_start: f32,
    pub t_end: f32,
    pub is_blank: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub t_start: f32,
    pub t_end: f32,
    pub tokens: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub text: String,
    pub t_start: f32,
    pub t_end: f32,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Utterance {
    pub text: String,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimestampGranularity {
    Token,
    Word,
    Segment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizationType {
    FP32,
    Int8,
}
/// Parameters for configuring Parakeet model loading.
#[derive(Debug, Clone)]
pub struct ParakeetModelParams {
    pub quantization: QuantizationType,
    pub tokenizer_path: Option<std::path::PathBuf>,
}

impl Default for ParakeetModelParams {
    fn default() -> Self {
        Self {
            quantization: QuantizationType::FP32,
            tokenizer_path: None,
        }
    }
}

impl ParakeetModelParams {
    pub fn int8() -> Self {
        Self {
            quantization: QuantizationType::Int8,
            tokenizer_path: None,
        }
    }
}

/// Parameters for configuring Parakeet inference behavior.
#[derive(Debug, Clone)]
pub struct ParakeetInferenceParams {
    pub timestamp_granularity: TimestampGranularity,
    /// Hypotheses kept by the beam search; 1 decodes greedily.
    pub beam_width: usize,
}

impl Default for ParakeetInferenceParams {
    fn default() -> Self {
        Self {
            timestamp_granularity: TimestampGranularity::Token,
            beam_width: DEFAULT_BEAM_WIDTH,
        }
    }
}

impl ParakeetInferenceParams {
    /// Greedy decoding, several times cheaper than the default beam: for
    /// previews and detection that must keep up with live audio.
    pub fn greedy() -> Self {
        Self {
            beam_width: 1,
            ..Self::default()
        }
    }
}

/// Parakeet speech recognition engine wrapper.
pub struct ParakeetEngine {
    pub model: Option<ParakeetModel>,
    pub loaded_model_path: Option<std::path::PathBuf>,
}

impl ParakeetEngine {
    pub fn new() -> Self {
        Self {
            model: None,
            loaded_model_path: None,
        }
    }
}
