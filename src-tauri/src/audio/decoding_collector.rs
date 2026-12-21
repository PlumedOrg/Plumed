//! Gathers the decoding details of one dictation's chunks (Plumed fork,
//! written with Claude Code). Details take memory in proportion to the audio
//! (about 0.5 MB a minute as JSON), so only the first `MAX_DETAILED_SECS` of a
//! dictation get them: with 60 s chunks, a 4 min dictation keeps chunks 1 to 3
//! and counts chunk 4 in `skipped_chunks`.

use crate::engine::decoding_details::DecodingDetails;
use crate::history::{ChunkDecoding, DictationDecoding};
use tauri::AppHandle;

/// Audio covered by decoding details per dictation.
pub const MAX_DETAILED_SECS: f32 = 180.0;

pub struct DecodingCollector {
    enabled: bool,
    used_secs: f32,
    decoding: DictationDecoding,
}

impl DecodingCollector {
    /// On when the setting is (the policy turns it off through `enforce`).
    pub fn new(app: &AppHandle) -> Self {
        Self::with(crate::settings::load_settings(app).decoding_details)
    }

    /// For the transcriptions that never keep details (CLI, local API).
    pub fn off() -> Self {
        Self::with(false)
    }

    fn with(enabled: bool) -> Self {
        Self {
            enabled,
            used_secs: 0.0,
            decoding: DictationDecoding::default(),
        }
    }

    /// Whether the next chunk, `secs` long, gets details. Counts it against
    /// the limit, or as skipped once past it.
    pub fn begin(&mut self, secs: f32) -> bool {
        if !self.enabled {
            return false;
        }
        if self.used_secs + secs > MAX_DETAILED_SECS {
            self.decoding.skipped_chunks += 1;
            return false;
        }
        self.used_secs += secs;
        true
    }

    /// The details of the chunk `begin` accepted.
    pub fn push(&mut self, audio_secs: f32, details: DecodingDetails) {
        self.decoding.chunks.push(ChunkDecoding {
            audio_secs,
            details,
        });
    }

    /// None when off, or when no chunk was decoded nor skipped (silence).
    pub fn finish(self) -> Option<DictationDecoding> {
        let decoding = self.decoding;
        match self.enabled && (!decoding.chunks.is_empty() || decoding.skipped_chunks > 0) {
            true => Some(decoding),
            false => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_records_nothing() {
        let mut collector = DecodingCollector::off();
        assert!(!collector.begin(10.0));
        assert_eq!(collector.finish(), None);
    }

    #[test]
    fn chunks_past_the_limit_are_skipped() {
        let mut collector = DecodingCollector::with(true);
        for _ in 0..3 {
            assert!(collector.begin(60.0));
            collector.push(60.0, DecodingDetails::default());
        }
        assert!(!collector.begin(1.0));
        assert!(!collector.begin(60.0));
        let decoding = collector.finish().unwrap();
        assert_eq!(decoding.chunks.len(), 3);
        assert_eq!(decoding.skipped_chunks, 2);
    }

    #[test]
    fn a_silent_dictation_has_no_details() {
        let mut collector = DecodingCollector::with(true);
        assert!(collector.begin(2.0));
        assert_eq!(collector.finish(), None);
    }
}
