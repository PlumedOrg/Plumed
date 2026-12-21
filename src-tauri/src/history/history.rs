use anyhow::{Context, Result};

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};

const MAX_HISTORY_ENTRIES: usize = 5;

use super::decoding::DictationDecoding;
use super::steps::StepText;
use super::types::{HistoryData, HistoryEntry};

fn get_history_file_path(app: &AppHandle) -> Result<PathBuf> {
    let app_data_dir = app.path().app_data_dir()?;
    if !app_data_dir.exists() {
        fs::create_dir_all(&app_data_dir)?;
    }
    Ok(app_data_dir.join("history.json"))
}

fn read_history(app: &AppHandle) -> Result<HistoryData> {
    let path = get_history_file_path(app)?;
    if !path.exists() {
        return Ok(HistoryData::default());
    }
    let content = fs::read_to_string(path)?;
    let data = serde_json::from_str(&content)?;
    Ok(data)
}

fn write_history(app: &AppHandle, data: &HistoryData) -> Result<()> {
    let path = get_history_file_path(app)?;
    let content = serde_json::to_string_pretty(data)?;
    crate::utils::atomic_file::write_atomic(&path, content)?;
    Ok(())
}

static HISTORY_MEM: OnceLock<Mutex<HistoryData>> = OnceLock::new();

fn memory_data() -> &'static Mutex<HistoryData> {
    HISTORY_MEM.get_or_init(|| Mutex::new(HistoryData::default()))
}

fn is_persist_enabled(app: &AppHandle) -> bool {
    crate::settings::load_settings(app).persist_history
}

pub fn purge_history_file(app: &AppHandle) -> Result<()> {
    let path = get_history_file_path(app)?;
    match path.exists() {
        true => {
            let _ = fs::remove_file(path);
        }
        false => {
            return Ok(());
        }
    }
    Ok(())
}

/// Plumed: `decoding` (decoding details) stays in memory with the entry.
pub fn add_transcription(
    app: &AppHandle,
    text: String,
    steps: Vec<StepText>,
    decoding: Option<DictationDecoding>,
) -> Result<()> {
    let mut data = if is_persist_enabled(app) {
        read_history(app)?
    } else {
        match memory_data().lock() {
            Ok(d) => d.clone(),
            Err(_) => HistoryData::default(),
        }
    };

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs() as i64;

    let id = data.next_id;
    let entry = HistoryEntry {
        id,
        timestamp,
        text,
        steps,
    };

    data.entries.insert(0, entry);
    data.next_id += 1;

    if data.entries.len() > MAX_HISTORY_ENTRIES {
        data.entries.truncate(MAX_HISTORY_ENTRIES);
    }
    let kept_ids: Vec<u64> = data.entries.iter().map(|entry| entry.id).collect();
    match decoding {
        Some(decoding) => super::decoding::insert(id, timestamp, decoding, &kept_ids),
        None => super::decoding::keep_only(&kept_ids),
    }

    if is_persist_enabled(app) {
        write_history(app, &data)?;
    } else if let Ok(mut guard) = memory_data().lock() {
        *guard = data.clone();
    }

    let _ = app.emit("history-updated", ());

    Ok(())
}

pub fn get_recent_transcriptions(app: &AppHandle) -> Result<Vec<HistoryEntry>> {
    let data = if is_persist_enabled(app) {
        read_history(app)?
    } else {
        match memory_data().lock() {
            Ok(d) => d.clone(),
            Err(_) => HistoryData::default(),
        }
    };
    Ok(data.entries)
}

pub fn get_last_transcription(app: &AppHandle) -> Result<String> {
    let data = if is_persist_enabled(app) {
        read_history(app)?
    } else {
        match memory_data().lock() {
            Ok(d) => d.clone(),
            Err(_) => HistoryData::default(),
        }
    };
    data.entries
        .first()
        .map(|entry| entry.text.clone())
        .context("History is empty")
}

/// Clears all transcription history entries and emits an event to notify the frontend.
pub fn clear_history(app: &AppHandle) -> Result<()> {
    if is_persist_enabled(app) {
        let mut data = read_history(app)?;
        data.entries.clear();
        write_history(app, &data)?;
    } else if let Ok(mut guard) = memory_data().lock() {
        guard.entries.clear();
    }
    super::decoding::clear();
    let _ = app.emit("history-updated", ());
    Ok(())
}

/// Plumed fork (amnesic retention, written with Claude Code): forgets the
/// entries recorded before `cutoff` (unix seconds), or every entry when
/// `cutoff` is `None`, in memory and in `history.json` (whatever
/// `persist_history` says, so a copy left by a former setting goes too).
/// Forgetting everything deletes the file.
pub fn forget_before(app: &AppHandle, cutoff: Option<i64>) -> Result<()> {
    super::decoding::forget_before(cutoff);
    let mut changed = match memory_data().lock() {
        Ok(mut guard) => drop_entries_before(&mut guard, cutoff),
        Err(_) => false,
    };
    let path = get_history_file_path(app)?;
    if path.exists() {
        match cutoff {
            None => {
                fs::remove_file(&path)?;
                changed = true;
            }
            Some(_) => {
                let mut data = read_history(app)?;
                if drop_entries_before(&mut data, cutoff) {
                    write_history(app, &data)?;
                    changed = true;
                }
            }
        }
    }
    if changed {
        let _ = app.emit("history-updated", ());
    }
    Ok(())
}

/// True when an entry was dropped.
fn drop_entries_before(data: &mut HistoryData, cutoff: Option<i64>) -> bool {
    let before = data.entries.len();
    match cutoff {
        Some(cutoff) => data.entries.retain(|entry| entry.timestamp >= cutoff),
        None => data.entries.clear(),
    }
    data.entries.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(timestamps: &[i64]) -> HistoryData {
        HistoryData {
            entries: timestamps
                .iter()
                .enumerate()
                .map(|(id, &timestamp)| HistoryEntry {
                    id: id as u64,
                    timestamp,
                    text: format!("dictation {id}"),
                    steps: Vec::new(),
                })
                .collect(),
            next_id: timestamps.len() as u64,
        }
    }

    #[test]
    fn entries_older_than_the_cutoff_are_dropped() {
        let mut history = data(&[300, 200, 100]);
        assert!(drop_entries_before(&mut history, Some(200)));
        let left: Vec<i64> = history.entries.iter().map(|e| e.timestamp).collect();
        assert_eq!(left, vec![300, 200]);
        // ids keep counting after a purge
        assert_eq!(history.next_id, 3);
        assert!(!drop_entries_before(&mut history, Some(200)));
    }

    #[test]
    fn no_cutoff_drops_everything() {
        let mut history = data(&[300, 200]);
        assert!(drop_entries_before(&mut history, None));
        assert!(history.entries.is_empty());
        assert!(!drop_entries_before(&mut HistoryData::default(), None));
    }
}
