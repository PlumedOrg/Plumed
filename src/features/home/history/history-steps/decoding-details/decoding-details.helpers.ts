// Plumed fork: decoding details of a history entry, as returned by the
// `get_decoding_details` command (src-tauri/src/history/decoding.rs and
// src-tauri/src/engine/decoding_details.rs). Written with Claude Code.

export interface Alternative {
    id: number;
    piece: string;
    logit: number | null;
    logp: number | null;
    boostBonus: number | null;
}

export interface TokenDetail {
    id: number;
    piece: string;
    /** Encoder frame (80 ms) the token was emitted at, from the chunk start. */
    frame: number;
    /** TDT duration, in frames. */
    duration: number;
    conf: number | null;
    logit: number | null;
    logp: number | null;
    boostBonus: number | null;
    /** Joint token and duration score of the step (beam only). */
    score: number | null;
    /** Emitted on the previous dictation's audio given as context, so not pasted. */
    inContext: boolean;
    alternatives: Alternative[];
}

export interface BeamHyp {
    score: number | null;
    normScore: number | null;
    emitted: number;
    nextFrame: number;
    /** Last pieces of the hypothesis, '▁' marking a word start. */
    tail: string;
}

export interface BeamFrame {
    frame: number;
    merged: number;
    hyps: BeamHyp[];
}

export interface GuardDetail {
    divergence: number | null;
    threshold: number | null;
    fellBack: boolean;
}

export interface ConfusionOption {
    text: string;
    score: number | null;
}

export interface ConfusionDetail {
    /** The decoded word first, then the candidates of its group. */
    options: ConfusionOption[];
    margin: number | null;
    replacedBy: number | null;
}

export interface DecodingDetails {
    beamWidth: number;
    boosted: boolean;
    tokens: TokenDetail[];
    beam: BeamFrame[];
    guard: GuardDetail | null;
    confusions: ConfusionDetail[];
    shortContext: { cutSecs: number } | null;
    hallucination: boolean;
}

export interface ChunkDecoding {
    audioSecs: number;
    details: DecodingDetails;
}

export interface DictationDecoding {
    chunks: ChunkDecoding[];
    skippedChunks: number;
}

/** Encoder frame length in seconds (`FRAME_SECS` in src-tauri/src/engine/engine.rs). */
export const FRAME_SECS = 0.08;

/** A number with fixed digits; '·' when not recorded (serde writes NaN and infinities as null). */
export const formatNumber = (value: number | null | undefined, digits = 3): string =>
    typeof value === 'number' && Number.isFinite(value) ? value.toFixed(digits) : '·';

/** A SentencePiece piece without its word start mark; '␣' for a bare mark. */
export const pieceLabel = (piece: string): string => {
    const stripped = piece.replace(/▁/g, '');
    return stripped === '' ? '␣' : stripped;
};

/** A beam tail as text: word start marks become spaces. */
export const tailText = (tail: string): string => tail.replace(/▁/g, ' ').trimStart();

export const startsWord = (piece: string): boolean => piece.startsWith('▁');

export type ConfidenceLevel = 'high' | 'mid' | 'low' | 'unknown';

export const confidenceLevel = (conf: number | null): ConfidenceLevel => {
    if (conf == null) return 'unknown';
    if (conf >= 0.8) return 'high';
    if (conf >= 0.5) return 'mid';
    return 'low';
};

export const isBoosted = (bonus: number | null): boolean => bonus != null && bonus > 0;

export interface DecodingSummary {
    tokens: number;
    boosted: number;
    boostSum: number;
}

/** Token and boost counts of a dictation, context tokens left out (they were not pasted). */
export const summarize = (decoding: DictationDecoding): DecodingSummary => {
    const tokens = decoding.chunks.flatMap((chunk) => chunk.details.tokens).filter((token) => !token.inContext);
    const boosted = tokens.filter((token) => isBoosted(token.boostBonus));
    return {
        tokens: tokens.length,
        boosted: boosted.length,
        boostSum: boosted.reduce((sum, token) => sum + (token.boostBonus ?? 0), 0),
    };
};

/** The kept beam right after the given frame was worked, if recorded. */
export const beamAt = (details: DecodingDetails, frame: number): BeamFrame | undefined =>
    details.beam.find((beamFrame) => beamFrame.frame === frame);
