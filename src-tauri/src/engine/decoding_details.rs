//! Decoding details (Plumed fork, written with Claude Code): what the beam
//! search saw while decoding a final transcription, shown in the history to
//! debug a misheard word. Port of ParakeetWeb's `collectDecodeDebug`.
//!
//! Off unless `ParakeetModel::record_details` is set, and only beam decodes
//! (width > 1) record: greedy runs (preview, guard comparison) never do. For
//! a 10 s dictation it holds about 120 tokens, each with its 5 best
//! alternatives, plus the beam at each frame where the winner emitted:
//!
//! ```text
//! tokens[3] = {piece: "▁cingul", frame: 21, duration: 2, conf: 0.41,
//!              logit: 9.1, logp: -0.9, boostBonus: 1.5, alternatives: [...]}
//! beam[3]   = {frame: 21, merged: 2, hyps: [{score: -4.2, tail: "▁le▁cingul"}, ...]}
//! ```
//!
//! Lives in memory only, next to its history entry (`history::decoding`).

use serde::Serialize;

/// Alternatives kept per token, best boosted logit first (ParakeetWeb's
/// `DEBUG_ALTERNATIVES_K`). The chosen token is added when not among them.
pub const ALTERNATIVES: usize = 5;
/// Last tokens of each beam hypothesis shown.
const BEAM_TAIL: usize = 8;

/// One beam decode, with the passes around it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodingDetails {
    pub beam_width: usize,
    /// Dictionary or phrase boosting was active.
    pub boosted: bool,
    /// The winning hypothesis, before the sound-alike pass.
    pub tokens: Vec<TokenDetail>,
    /// The kept beam after each frame where the winner emitted a token.
    pub beam: Vec<BeamFrame>,
    /// None when boosting was off or the decode had too few tokens to judge.
    pub guard: Option<GuardDetail>,
    pub confusions: Vec<ConfusionDetail>,
    /// Set when the short dictation context was decoded with it.
    pub short_context: Option<ShortContextDetail>,
    /// The hallucination filter dropped this transcription.
    pub hallucination: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenDetail {
    pub id: i32,
    pub piece: String,
    pub frame: usize,
    /// TDT duration in frames (0 emits again on the same frame).
    pub duration: usize,
    /// Probability from the raw logits.
    pub conf: f32,
    pub logit: f32,
    /// True log-probability (raw logits).
    pub logp: f32,
    /// Boosted minus raw logit.
    pub boost_bonus: f32,
    /// Score the step added: logp + boost bonus + duration log-probability.
    pub score: f64,
    /// Part of the short dictation context, not of this dictation.
    pub in_context: bool,
    pub alternatives: Vec<Alternative>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub id: i32,
    pub piece: String,
    pub logit: f32,
    pub logp: f32,
    pub boost_bonus: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeamFrame {
    pub frame: usize,
    /// Duplicates collapsed on this frame.
    pub merged: usize,
    pub hyps: Vec<BeamHyp>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BeamHyp {
    pub score: f64,
    pub norm_score: f64,
    pub emitted: usize,
    pub next_frame: usize,
    #[serde(skip)]
    pub tail_ids: Vec<i32>,
    /// Last `BEAM_TAIL` pieces joined, word starts as '▁'.
    pub tail: String,
}

impl BeamHyp {
    pub(super) fn new(tokens: &[i32], score: f64, next_frame: usize) -> Self {
        Self {
            score,
            norm_score: score / tokens.len().max(1) as f64,
            emitted: tokens.len(),
            next_frame,
            tail_ids: tokens[tokens.len().saturating_sub(BEAM_TAIL)..].to_vec(),
            tail: String::new(),
        }
    }
}

/// The divergence guard's verdict (see `engine::decode_sequence`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardDetail {
    /// Share of tokens differing between the boosted and the unboosted
    /// greedy decode.
    pub divergence: f32,
    pub threshold: f32,
    /// The boosted decode was dropped for an unboosted one.
    pub fell_back: bool,
}

/// One word the sound-alike pass re-scored.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfusionDetail {
    /// Options as spoken, the decoded word first, with their alignment score.
    pub options: Vec<ConfusionOption>,
    /// Nats a candidate had to win by.
    pub margin: f64,
    /// Index in `options` of the replacement, None when the decoded word stayed.
    pub replaced_by: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfusionOption {
    pub text: String,
    pub score: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortContextDetail {
    /// Seconds of previous speech decoded before this dictation.
    pub cut_secs: f32,
}

impl DecodingDetails {
    pub(super) fn new(beam_width: usize, boosted: bool) -> Self {
        Self {
            beam_width,
            boosted,
            ..Self::default()
        }
    }

    /// Fills every piece and tail from the vocabulary.
    pub(super) fn resolve_pieces(&mut self, vocab: &[String]) {
        let piece = |id: i32| vocab.get(id as usize).cloned().unwrap_or_default();
        for token in &mut self.tokens {
            token.piece = piece(token.id);
            for alternative in &mut token.alternatives {
                alternative.piece = piece(alternative.id);
            }
        }
        for hyp in self.beam.iter_mut().flat_map(|frame| &mut frame.hyps) {
            hyp.tail = hyp.tail_ids.iter().map(|&id| piece(id)).collect();
        }
    }

    /// Marks the tokens before `cut_secs` (`frame_secs` per frame) as the
    /// short dictation context.
    pub fn mark_context(&mut self, cut_secs: f32, frame_secs: f32) {
        self.short_context = Some(ShortContextDetail { cut_secs });
        for token in &mut self.tokens {
            token.in_context = (token.frame as f32) * frame_secs < cut_secs;
        }
    }

    /// Keeps only the beam frames where the winner emitted.
    pub(super) fn keep_emitting_frames(&mut self) {
        let frames: std::collections::HashSet<usize> =
            self.tokens.iter().map(|token| token.frame).collect();
        self.beam.retain(|frame| frames.contains(&frame.frame));
    }
}

/// What one joint row offers, kept to record whichever candidate wins.
pub(super) struct StepEvidence {
    log_z: f64,
    alternatives: Vec<Alternative>,
}

impl StepEvidence {
    /// `best` = the `ALTERNATIVES` best tokens by boosted logit.
    pub(super) fn new(logits: &[f32], boosted: &[f32], best: &[usize], log_z: f64) -> Self {
        let alternatives = best
            .iter()
            .map(|&id| alternative(logits, boosted, id, log_z))
            .collect();
        Self {
            log_z,
            alternatives,
        }
    }

    /// The record of emitting `id` on `frame` for `duration` frames.
    pub(super) fn token(
        &self,
        logits: &[f32],
        boosted: &[f32],
        id: i32,
        frame: usize,
        duration: usize,
        score: f64,
    ) -> TokenDetail {
        let chosen = alternative(logits, boosted, id as usize, self.log_z);
        let mut alternatives = self.alternatives.clone();
        if !alternatives.iter().any(|a| a.id == id) {
            alternatives.push(chosen.clone());
        }
        TokenDetail {
            id,
            piece: String::new(),
            frame,
            duration,
            conf: chosen.logp.exp(),
            logit: chosen.logit,
            logp: chosen.logp,
            boost_bonus: chosen.boost_bonus,
            score,
            in_context: false,
            alternatives,
        }
    }
}

fn alternative(logits: &[f32], boosted: &[f32], id: usize, log_z: f64) -> Alternative {
    let logit = logits.get(id).copied().unwrap_or(f32::NEG_INFINITY);
    let boosted = boosted.get(id).copied().unwrap_or(logit);
    Alternative {
        id: id as i32,
        piece: String::new(),
        logit,
        logp: (logit as f64 - log_z) as f32,
        boost_bonus: boosted - logit,
    }
}

/// The records of a hypothesis, newest first, shared with its children so a
/// beam step clones in constant time.
#[derive(Debug)]
pub(super) struct RecordNode {
    pub token: TokenDetail,
    pub prev: Option<std::rc::Rc<RecordNode>>,
}

/// The records of `last` and its ancestors, oldest first.
pub(super) fn collect_records(last: Option<&std::rc::Rc<RecordNode>>) -> Vec<TokenDetail> {
    let mut records = Vec::new();
    let mut node = last;
    while let Some(current) = node {
        records.push(current.token.clone());
        node = current.prev.as_ref();
    }
    records.reverse();
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn vocab() -> Vec<String> {
        ["<blk>", "▁le", "▁cingul", "aire", "▁Singul"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn a_token_record_carries_the_true_log_prob_and_the_boost_bonus() {
        let logits = [0.0, 1.0, 2.0, 0.5, 1.5];
        let boosted = [0.0, 1.0, 2.0, 0.5, 4.0];
        let log_z = crate::engine::beam::log_sum_exp(&logits);
        let evidence = StepEvidence::new(&logits, &boosted, &[4, 2], log_z);
        let token = evidence.token(&logits, &boosted, 4, 7, 2, -0.3);
        assert_eq!((token.frame, token.duration, token.score), (7, 2, -0.3));
        assert!((token.logp as f64 - (1.5 - log_z)).abs() < 1e-6);
        assert!((token.conf - token.logp.exp()).abs() < 1e-6);
        assert!((token.boost_bonus - 2.5).abs() < 1e-6);
        assert_eq!(
            token.alternatives.iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![4, 2]
        );
    }

    #[test]
    fn the_chosen_token_joins_the_alternatives_when_outside_the_best() {
        let logits = [0.0, 1.0, 2.0, 0.5, 1.5];
        let evidence = StepEvidence::new(&logits, &logits, &[2, 4], 0.0);
        let token = evidence.token(&logits, &logits, 3, 0, 1, 0.0);
        assert_eq!(
            token.alternatives.iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![2, 4, 3]
        );
    }

    #[test]
    fn records_come_back_oldest_first() {
        let record = |id| TokenDetail {
            id,
            ..TokenDetail::default()
        };
        let first = Rc::new(RecordNode {
            token: record(1),
            prev: None,
        });
        let second = Rc::new(RecordNode {
            token: record(2),
            prev: Some(Rc::clone(&first)),
        });
        let ids: Vec<i32> = collect_records(Some(&second))
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, vec![1, 2]);
        assert!(collect_records(None).is_empty());
    }

    #[test]
    fn pieces_tails_and_context_are_filled_after_decoding() {
        let mut details = DecodingDetails::new(5, true);
        details.tokens = vec![
            TokenDetail {
                id: 1,
                frame: 3,
                alternatives: vec![Alternative {
                    id: 4,
                    ..Alternative::default()
                }],
                ..TokenDetail::default()
            },
            TokenDetail {
                id: 2,
                frame: 30,
                ..TokenDetail::default()
            },
        ];
        details.beam = vec![
            BeamFrame {
                frame: 3,
                merged: 0,
                hyps: vec![BeamHyp::new(&[1, 2, 3], -3.0, 4)],
            },
            BeamFrame {
                frame: 4,
                ..BeamFrame::default()
            },
        ];
        details.resolve_pieces(&vocab());
        details.keep_emitting_frames();
        details.mark_context(1.0, 0.08);
        assert_eq!(details.tokens[0].piece, "▁le");
        assert_eq!(details.tokens[0].alternatives[0].piece, "▁Singul");
        assert_eq!(details.beam.len(), 1);
        assert_eq!(details.beam[0].hyps[0].tail, "▁le▁cingulaire");
        assert_eq!(details.beam[0].hyps[0].norm_score, -1.0);
        assert!(details.tokens[0].in_context);
        assert!(!details.tokens[1].in_context);
    }

    #[test]
    fn a_beam_tail_keeps_the_last_tokens() {
        let tokens: Vec<i32> = (0..20).collect();
        assert_eq!(
            BeamHyp::new(&tokens, 0.0, 0).tail_ids,
            (12..20).collect::<Vec<_>>()
        );
    }
}
