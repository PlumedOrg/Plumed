//! Decoding details of the history entries (Plumed fork, written with Claude
//! Code). In memory only, never in `history.json` even with
//! `persist_history`: an entry's details go when the entry goes (five
//! newest, amnesic retention, clear, reset), or when the setting is turned off.

use crate::engine::decoding_details::DecodingDetails;
use serde::Serialize;
use std::sync::{Arc, Mutex};

/// The decoding details of one dictation, chunk by chunk.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationDecoding {
    pub chunks: Vec<ChunkDecoding>,
    /// Chunks past the length limit, decoded without details.
    pub skipped_chunks: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkDecoding {
    /// Length of the chunk's audio, before slow-down and pause shortening.
    pub audio_secs: f32,
    pub details: DecodingDetails,
}

struct Stored {
    id: u64,
    timestamp: i64,
    decoding: Arc<DictationDecoding>,
}

static STORE: Mutex<Vec<Stored>> = Mutex::new(Vec::new());

fn with_store<T>(f: impl FnOnce(&mut Vec<Stored>) -> T) -> T {
    let mut guard = STORE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

/// Keeps `decoding` for entry `id`, then drops the details of entries no
/// longer in `kept_ids` (the history after truncation).
pub(super) fn insert(id: u64, timestamp: i64, decoding: DictationDecoding, kept_ids: &[u64]) {
    with_store(|store| {
        store.push(Stored {
            id,
            timestamp,
            decoding: Arc::new(decoding),
        });
        store.retain(|stored| kept_ids.contains(&stored.id));
    });
}

/// Drops the details of entries no longer in `kept_ids`.
pub(super) fn keep_only(kept_ids: &[u64]) {
    with_store(|store| store.retain(|stored| kept_ids.contains(&stored.id)));
}

/// Same cutoff as `history::forget_before`.
pub(super) fn forget_before(cutoff: Option<i64>) {
    with_store(|store| match cutoff {
        Some(cutoff) => store.retain(|stored| stored.timestamp >= cutoff),
        None => store.clear(),
    });
}

pub fn clear() {
    forget_before(None);
}

pub fn get(id: u64) -> Option<Arc<DictationDecoding>> {
    with_store(|store| {
        store
            .iter()
            .find(|stored| stored.id == id)
            .map(|stored| stored.decoding.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the store is a process-wide static.
    #[test]
    fn details_leave_with_their_entry() {
        clear();
        let decoding = |skipped| DictationDecoding {
            chunks: Vec::new(),
            skipped_chunks: skipped,
        };
        insert(1, 100, decoding(1), &[1]);
        insert(2, 200, decoding(2), &[2, 1]);
        assert_eq!(get(1).map(|d| d.skipped_chunks), Some(1));

        // truncated out of the history
        insert(3, 300, decoding(3), &[3, 2]);
        assert!(get(1).is_none());
        assert!(get(2).is_some());

        // amnesic retention
        forget_before(Some(300));
        assert!(get(2).is_none());
        assert!(get(3).is_some());

        keep_only(&[]);
        assert!(get(3).is_none());

        insert(4, 400, decoding(0), &[4]);
        clear();
        assert!(get(4).is_none());
    }
}
