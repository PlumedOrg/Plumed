//! Plumed fork (written with Claude Code): opt-in backup of the meeting in
//! progress, so a crash or a power cut does not lose it. Each part has its own
//! setting: the audio (`audio.wav`, 16 kHz mono, flushed after each chunk so
//! the file stays readable), the raw transcript (`transcript.json`) and the
//! metadata (`meeting.json`). The backup lives in the temporary folder, or in
//! the app data folder when persistent, and is deleted by "New meeting".

use super::transcript::Line;
use crate::diarization::sortformer::SpeakerCache;
use anyhow::{Context, Result};
use hound::{WavReader, WavSpec, WavWriter};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const AUDIO: &str = "audio.wav";
const TEXT: &str = "transcript.json";
const METADATA: &str = "meeting.json";
/// The diarization state (speaker cache and slot voices), saved with the
/// transcript so a resume keeps the speaker letters.
const DIARIZATION: &str = "diarization.json";
const DIR_NAME: &str = "plumed-meeting-backup";
/// The audio of a backup resumed without its transcript is moved into this
/// private folder of the temporary root and transcribed again like a file,
/// then deleted as soon as it is open (`MeetingState::resume_backup`).
const RESUMED_DIR: &str = "plumed-meeting-resumed";
/// Where versions up to 1.9.6 left that audio, loose in the shared temporary
/// folder and never deleted after reading: still cleaned up.
const OLD_RESUMED_AUDIO: &str = "plumed-meeting-resumed.wav";
/// Everything a temporary root can hold.
const TEMP_ENTRIES: [&str; 3] = [DIR_NAME, RESUMED_DIR, OLD_RESUMED_AUDIO];
const SAMPLE_RATE: u32 = 16000;

/// What the settings ask to save.
#[derive(Clone, Copy, Default)]
pub struct Parts {
    pub audio: bool,
    pub text: bool,
    pub metadata: bool,
}

impl Parts {
    fn any(self) -> bool {
        self.audio || self.text || self.metadata
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Metadata {
    /// Unix seconds.
    started_at: u64,
    updated_at: u64,
    processed_secs: f64,
}

/// A backup left by a previous run, for the startup dialog.
#[derive(Serialize, Clone)]
pub struct Found {
    #[serde(skip)]
    dir: PathBuf,
    pub lines: usize,
    pub processed_secs: f64,
    pub has_audio: bool,
    pub has_text: bool,
    /// Unix seconds, when the metadata was saved.
    pub updated_at: Option<u64>,
}

/// The diarization state of a meeting in progress: enough to continue with
/// the same speaker slots, and their letters, after a restart.
#[derive(Serialize, Deserialize)]
pub struct DiarizationState {
    /// The model folder and step graph the cache was built with.
    pub stamp: String,
    /// Voice id of each diarization slot.
    pub slot_voice: Vec<Option<usize>>,
    /// The speaker cache, the slots' memory.
    pub cache: SpeakerCache,
}

/// A transcript to continue.
pub struct Restored {
    pub lines: Vec<Line>,
    pub processed_secs: f64,
    /// The meeting's audio from its start, when backed up all along (to
    /// recognize its voices).
    pub audio: Option<PathBuf>,
    /// The diarization state, when the backup has one. Read only when the
    /// backup is actually resumed, not when the startup dialog lists it:
    /// the cache file is megabytes. Boxed to keep `Restored` small.
    pub diarization: Option<Box<DiarizationState>>,
}

/// The backup of the meeting in progress.
pub struct Backup {
    dir: PathBuf,
    parts: Parts,
    audio: Option<WavWriter<BufWriter<File>>>,
    started_at: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Where the temporary backup goes: RAM on Linux (`/dev/shm`, a tmpfs gone at
/// reboot) since `/tmp` is on disk on Ubuntu, else the system temp folder.
fn temp_root() -> PathBuf {
    #[cfg(target_os = "linux")]
    let ram = Some(Path::new("/dev/shm"));
    #[cfg(not(target_os = "linux"))]
    let ram = None;
    pick_temp_root(ram, std::env::temp_dir())
}

/// `ram` when it is a folder we can write to, else `fallback`.
fn pick_temp_root(ram: Option<&Path>, fallback: PathBuf) -> PathBuf {
    match ram {
        Some(dir) if is_writable_dir(dir) => dir.to_path_buf(),
        _ => fallback,
    }
}

fn is_writable_dir(dir: &Path) -> bool {
    let probe = dir.join(format!(".plumed-probe-{}", std::process::id()));
    let writable = File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    writable
}

/// The temporary folders, where a backup is written first: 1.6.0 wrote it in
/// the system temp folder (on disk), still searched so its backup is offered.
fn temp_roots() -> Vec<PathBuf> {
    let mut roots = vec![temp_root(), std::env::temp_dir()];
    roots.dedup();
    roots
}

fn temp_dir() -> PathBuf {
    temp_root().join(DIR_NAME)
}

fn persistent_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("meeting-backup"))
}

/// Both locations: a backup may predate a change of the setting.
fn locations(app: &AppHandle) -> Vec<PathBuf> {
    temp_roots()
        .into_iter()
        .map(|root| root.join(DIR_NAME))
        .chain(persistent_dir(app))
        .collect()
}

fn parts_of(app: &AppHandle) -> (Parts, bool) {
    let s = crate::settings::load_settings(app);
    let parts = Parts {
        audio: s.meeting_backup_audio,
        text: s.meeting_backup_text,
        metadata: s.meeting_backup_metadata,
    };
    (parts, s.meeting_backup_persistent)
}

fn remove_dir(dir: &Path) {
    if dir.exists() {
        if let Err(e) = std::fs::remove_dir_all(dir) {
            warn!("Meeting backup: cannot delete {dir:?}: {e}");
        }
    }
}

fn delete_backups(app: &AppHandle) {
    for dir in locations(app) {
        remove_dir(&dir);
    }
}

/// Deletes every backup and the audio of a resumed one.
pub fn delete(app: &AppHandle) {
    delete_backups(app);
    for root in temp_roots() {
        remove_dir(&root.join(RESUMED_DIR));
        remove_file(&root.join(OLD_RESUMED_AUDIO));
    }
}

pub(super) fn remove_file(path: &Path) {
    if path.exists() {
        if let Err(e) = std::fs::remove_file(path) {
            warn!("Meeting backup: cannot delete {path:?}: {e}");
        }
    }
}

/// Windows never empties `%TEMP%`: a temporary backup untouched for this
/// long is deleted at startup, before the Resume/Delete prompt (author's
/// choice, 2026-11-29). Never the persistent one.
const MAX_TEMP_AGE: Duration = Duration::from_secs(24 * 3600);

/// When anything in `path` (a file, or a folder and its files) was last written.
fn last_written(path: &Path) -> Option<SystemTime> {
    let own = std::fs::symlink_metadata(path).ok()?.modified().ok();
    let files = std::fs::read_dir(path).into_iter().flatten().flatten();
    files
        .filter_map(|entry| entry.metadata().ok()?.modified().ok())
        .chain(own)
        .max()
}

/// Deletes the temporary backup folders and resumed audio of `roots` not
/// written for more than `max_age` at `now`.
fn remove_stale(roots: &[PathBuf], now: SystemTime, max_age: Duration) {
    for path in roots
        .iter()
        .flat_map(|root| TEMP_ENTRIES.map(|name| root.join(name)))
    {
        let Some(written) = last_written(&path) else {
            continue;
        };
        if now.duration_since(written).unwrap_or_default() <= max_age {
            continue;
        }
        info!("Meeting backup: deleting {path:?}, untouched for over a day");
        if path.is_dir() {
            remove_dir(&path);
        } else if let Err(e) = std::fs::remove_file(&path) {
            warn!("Meeting backup: cannot delete {path:?}: {e}");
        }
    }
}

pub fn find(app: &AppHandle) -> Option<Found> {
    if cfg!(windows) {
        remove_stale(&temp_roots(), SystemTime::now(), MAX_TEMP_AGE);
    }
    locations(app).into_iter().find_map(|dir| find_in(&dir))
}

fn find_in(dir: &Path) -> Option<Found> {
    let audio = dir.join(AUDIO);
    let lines = read_lines(dir);
    let has_audio = audio_secs(&audio).is_some_and(|secs| secs > 0.0);
    if lines.is_none() && !has_audio {
        return None;
    }
    let metadata = read_metadata(dir);
    let restored = restored_in(dir, lines.clone().unwrap_or_default(), metadata);
    Some(Found {
        dir: dir.to_path_buf(),
        lines: lines.as_ref().map_or(0, Vec::len),
        processed_secs: restored.processed_secs,
        has_audio,
        has_text: lines.is_some(),
        updated_at: metadata.map(|m| m.updated_at),
    })
}

/// How far the meeting went: the metadata knows, else the audio length, else
/// the end of the last line.
fn restored_in(dir: &Path, lines: Vec<Line>, metadata: Option<Metadata>) -> Restored {
    let processed_secs = metadata
        .map(|m| m.processed_secs)
        .or_else(|| audio_secs(&dir.join(AUDIO)))
        .or_else(|| lines.last().map(|line| line.end))
        .unwrap_or(0.0);
    let audio = dir.join(AUDIO);
    let whole = audio_secs(&audio).is_some_and(|secs| (secs - processed_secs).abs() < 1.0);
    Restored {
        lines,
        processed_secs,
        audio: whole.then_some(audio),
        diarization: None,
    }
}

fn read_lines(dir: &Path) -> Option<Vec<Line>> {
    let text = std::fs::read_to_string(dir.join(TEXT)).ok()?;
    serde_json::from_str(&text)
        .map_err(|e| warn!("Meeting backup: unreadable transcript: {e}"))
        .ok()
}

fn read_metadata(dir: &Path) -> Option<Metadata> {
    let text = std::fs::read_to_string(dir.join(METADATA)).ok()?;
    serde_json::from_str(&text).ok()
}

fn read_diarization(dir: &Path) -> Option<DiarizationState> {
    let text = std::fs::read_to_string(dir.join(DIARIZATION)).ok()?;
    serde_json::from_str(&text)
        .map_err(|e| warn!("Meeting backup: unreadable diarization state: {e}"))
        .ok()
}

fn audio_secs(path: &Path) -> Option<f64> {
    let reader = WavReader::open(path).ok()?;
    Some(reader.len() as f64 / reader.spec().sample_rate as f64)
}

/// How to continue a backup left by a previous run.
pub enum Resume {
    /// Continue its transcript.
    Text(Restored),
    /// Transcribe its audio again, from this file.
    Audio(PathBuf),
}

/// The transcript when there is one, else the audio, moved out of the
/// backup folder (the new meeting starts a new backup).
pub fn take(app: &AppHandle) -> Result<Option<Resume>> {
    let Some(found) = find(app) else {
        return Ok(None);
    };
    if found.has_text {
        let lines = read_lines(&found.dir).unwrap_or_default();
        let mut restored = restored_in(&found.dir, lines, read_metadata(&found.dir));
        // megabytes: read only now that the backup is really resumed
        restored.diarization = read_diarization(&found.dir).map(Box::new);
        return Ok(Some(Resume::Text(restored)));
    }
    move_to_resumed(&found.dir.join(AUDIO), &temp_root().join(RESUMED_DIR))
        .map(|resumed| Some(Resume::Audio(resumed)))
}

/// Moves the backed up `audio` into the private folder `dir` (the
/// temporary root is shared by every account) and returns its new path.
fn move_to_resumed(audio: &Path, dir: &Path) -> Result<PathBuf> {
    crate::audio::helpers::ensure_private_dir(dir)?;
    let resumed = dir.join(AUDIO);
    // a rename cannot cross volumes (persistent backup, temporary folder);
    // after a copy, the new meeting deletes the old backup when it starts
    if std::fs::rename(audio, &resumed).is_err() {
        std::fs::copy(audio, &resumed).context("cannot copy the backed up audio")?;
    }
    Ok(resumed)
}

impl Backup {
    /// The backup of a new meeting (`resumed` is false: older backups are
    /// deleted) or of a resumed one (its files are continued). None when the
    /// settings save nothing.
    pub fn open(app: &AppHandle, resumed: bool) -> Option<Self> {
        let (parts, persistent) = parts_of(app);
        let dir = if persistent {
            persistent_dir(app)?
        } else {
            temp_dir()
        };
        if !resumed {
            // not the audio of a resumed backup: it may be read right now
            delete_backups(app);
        }
        if !parts.any() {
            return None;
        }
        Self::open_in(dir, parts)
            .map_err(|e| warn!("Meeting backup disabled: {e:#}"))
            .ok()
    }

    fn open_in(dir: PathBuf, parts: Parts) -> Result<Self> {
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent).with_context(|| format!("cannot create {parent:?}"))?;
        }
        // the temporary folders are shared by every account: never use a
        // folder or symlink someone else planted there
        crate::audio::helpers::ensure_private_dir(&dir)?;
        // a part turned off since is not kept
        for (on, name) in [
            (parts.audio, AUDIO),
            (parts.text, TEXT),
            (parts.metadata, METADATA),
            (parts.text, DIARIZATION),
        ] {
            if !on {
                let _ = std::fs::remove_file(dir.join(name));
            }
        }
        let audio = if parts.audio {
            let path = dir.join(AUDIO);
            Some(match WavWriter::append(&path) {
                Ok(writer) if writer.spec().sample_rate == SAMPLE_RATE => writer,
                _ => WavWriter::create(&path, wav_spec())
                    .with_context(|| format!("cannot create {path:?}"))?,
            })
        } else {
            None
        };
        let started_at = read_metadata(&dir).map_or_else(now, |m| m.started_at);
        Ok(Self {
            dir,
            parts,
            audio,
            started_at,
        })
    }

    /// New meeting audio, 16 kHz.
    pub fn add_audio(&mut self, samples: &[f32]) {
        let Some(writer) = self.audio.as_mut() else {
            return;
        };
        let written = samples
            .iter()
            .try_for_each(|s| writer.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16))
            .and_then(|()| writer.flush());
        if let Err(e) = written {
            warn!("Meeting backup: audio not saved, stopping its backup: {e}");
            self.audio = None;
        }
    }

    /// Wall-clock silence (a gap between recordings, Réunion), so the audio
    /// stays 1:1 with the meeting timeline. Written in 1 s blocks: a long
    /// gap must not sit in memory.
    pub fn add_silence(&mut self, samples: usize) {
        let Some(writer) = self.audio.as_mut() else {
            return;
        };
        let block = vec![0i16; SAMPLE_RATE as usize];
        let mut left = samples;
        let written = loop {
            if left == 0 {
                break writer.flush();
            }
            let n = left.min(block.len());
            if let Err(e) = block[..n].iter().try_for_each(|&s| writer.write_sample(s)) {
                break Err(e);
            }
            left -= n;
        };
        if let Err(e) = written {
            warn!("Meeting backup: silence not saved, stopping its backup: {e}");
            self.audio = None;
        }
    }

    /// The transcript and how far the meeting went.
    pub fn save(&self, lines: &[Line], processed_secs: f64) {
        if self.parts.text {
            self.write(TEXT, &lines);
        }
        if self.parts.metadata {
            let metadata = Metadata {
                started_at: self.started_at,
                updated_at: now(),
                processed_secs,
            };
            self.write(METADATA, &metadata);
        }
    }

    /// The diarization state, saved with the transcript part: a resume then
    /// keeps the speaker slots and their letters.
    pub fn save_diarization(&self, state: &DiarizationState) {
        if self.parts.text {
            self.write(DIARIZATION, state);
        }
    }

    /// Written aside then renamed, so a crash leaves the previous version.
    fn write(&self, name: &str, value: &impl Serialize) {
        let path = self.dir.join(name);
        let written = serde_json::to_vec(value)
            .map_err(std::io::Error::other)
            .and_then(|json| crate::utils::atomic_file::write_atomic(&path, json));
        if let Err(e) = written {
            warn!("Meeting backup: cannot save {path:?}: {e}");
        }
    }
}

fn wav_spec() -> WavSpec {
    WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diarization::types::SortformerConfig;

    fn line(speaker: usize, start: f64, end: f64, text: &str) -> Line {
        Line {
            speaker,
            start,
            end,
            text: text.into(),
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumed_backup_test_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const ALL: Parts = Parts {
        audio: true,
        text: true,
        metadata: true,
    };

    #[test]
    fn the_temporary_backup_goes_to_ram_when_it_can() {
        let ram = scratch("ram");
        std::fs::create_dir_all(&ram).unwrap();
        let fallback = PathBuf::from("/fallback");
        assert_eq!(pick_temp_root(Some(&ram), fallback.clone()), ram);
        assert_eq!(pick_temp_root(None, fallback.clone()), fallback);
        let missing = ram.join("missing");
        assert_eq!(pick_temp_root(Some(&missing), fallback.clone()), fallback);
        // the probe leaves nothing behind
        assert_eq!(std::fs::read_dir(&ram).unwrap().count(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&ram, std::fs::Permissions::from_mode(0o500)).unwrap();
            // root writes anyway, so only check where the folder is really read only
            if File::create(ram.join("x")).is_err() {
                assert_eq!(pick_temp_root(Some(&ram), fallback.clone()), fallback);
            }
            std::fs::set_permissions(&ram, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let _ = std::fs::remove_dir_all(&ram);
    }

    #[test]
    fn only_stale_temporary_backups_are_removed() {
        let day = Duration::from_secs(24 * 3600);
        let fresh = scratch("stale-fresh");
        let old = scratch("stale-old");
        for root in [&fresh, &old] {
            std::fs::create_dir_all(root.join(DIR_NAME)).unwrap();
            std::fs::write(root.join(DIR_NAME).join(TEXT), "[]").unwrap();
            std::fs::write(root.join(OLD_RESUMED_AUDIO), "x").unwrap();
            std::fs::create_dir_all(root.join(RESUMED_DIR)).unwrap();
            std::fs::write(root.join(RESUMED_DIR).join(AUDIO), "x").unwrap();
        }
        let now = SystemTime::now();
        // seen from two days later, only `old` is passed: `fresh` is checked
        // with the real clock
        remove_stale(std::slice::from_ref(&fresh), now, day);
        remove_stale(std::slice::from_ref(&old), now + 2 * day, day);
        assert!(fresh.join(DIR_NAME).join(TEXT).exists());
        assert!(fresh.join(OLD_RESUMED_AUDIO).exists());
        assert!(fresh.join(RESUMED_DIR).join(AUDIO).exists());
        assert!(!old.join(DIR_NAME).exists());
        assert!(!old.join(OLD_RESUMED_AUDIO).exists());
        assert!(!old.join(RESUMED_DIR).exists());
        // the root itself (the system temp folder) is left alone
        assert!(old.exists());
        for root in [fresh, old] {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn a_recent_file_keeps_an_old_folder() {
        let root = scratch("stale-recent-file");
        let dir = root.join(DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let audio = File::create(dir.join(AUDIO)).unwrap();
        let later = SystemTime::now() + Duration::from_secs(3 * 24 * 3600);
        audio.set_modified(later).unwrap();
        // the folder is days older than now + 2 days, its audio is not
        remove_stale(
            std::slice::from_ref(&root),
            later,
            Duration::from_secs(24 * 3600),
        );
        assert!(dir.join(AUDIO).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_old_temp_folder_is_still_searched() {
        let roots = temp_roots();
        assert_eq!(roots[0], temp_root());
        assert!(roots.contains(&std::env::temp_dir()));
        #[cfg(target_os = "linux")]
        if is_writable_dir(Path::new("/dev/shm")) {
            assert_eq!(roots[0], PathBuf::from("/dev/shm"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_planted_backup_folder_is_refused() {
        let root = scratch("planted");
        let target = root.join("elsewhere");
        std::fs::create_dir_all(&target).unwrap();
        let dir = root.join(DIR_NAME);
        std::os::unix::fs::symlink(&target, &dir).unwrap();
        assert!(Backup::open_in(dir, ALL).is_err());
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resumed_audio_goes_to_a_private_folder() {
        use std::os::unix::fs::PermissionsExt;
        let root = scratch("resumed-private");
        std::fs::create_dir_all(root.join(DIR_NAME)).unwrap();
        let audio = root.join(DIR_NAME).join(AUDIO);
        std::fs::write(&audio, "wav").unwrap();
        let resumed = move_to_resumed(&audio, &root.join(RESUMED_DIR)).unwrap();
        assert_eq!(resumed, root.join(RESUMED_DIR).join(AUDIO));
        assert_eq!(std::fs::read_to_string(&resumed).unwrap(), "wav");
        assert!(!audio.exists());
        let mode = std::fs::metadata(root.join(RESUMED_DIR))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_planted_resumed_folder_is_refused() {
        let root = scratch("resumed-planted");
        let target = root.join("elsewhere");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(root.join(AUDIO), "wav").unwrap();
        let dir = root.join(RESUMED_DIR);
        std::os::unix::fs::symlink(&target, &dir).unwrap();
        assert!(move_to_resumed(&root.join(AUDIO), &dir).is_err());
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resumed_audio_deleted_once_open_is_still_read_to_the_end() {
        let root = scratch("resumed-read");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join(AUDIO);
        let mut writer = WavWriter::create(&path, wav_spec()).unwrap();
        for i in 0..SAMPLE_RATE * 3 {
            writer.write_sample((i % 100) as i16).unwrap();
        }
        writer.finalize().unwrap();
        let decoder = crate::audio::helpers::open_audio_file(&path).unwrap();
        remove_file(&path);
        assert!(!path.exists());
        let samples: usize = crate::audio::helpers::mono_blocks(decoder, 1)
            .map(|block| block.len())
            .sum();
        assert_eq!(samples, SAMPLE_RATE as usize * 3);
        let _ = std::fs::remove_dir_all(&root);
    }

    // A tiny diarization model for the state round-trip tests.
    fn diarization_state(stamp: &str) -> DiarizationState {
        let config: SortformerConfig = serde_json::from_str(
            r#"{
                "hidden_size": 2,
                "subsampling_factor": 8,
                "num_speakers": 2,
                "offline": {
                    "chunk_length": 4,
                    "chunk_right_context": 2,
                    "fifo_length": 2,
                    "speaker_cache_update_period": 3
                },
                "speaker_cache": {
                    "length": 8,
                    "silence_frames_per_speaker": 1,
                    "prediction_score_threshold": 0.25,
                    "latest_frames_score_boost": 0.05,
                    "min_positive_scores_rate": 0.5,
                    "strong_boost_rate": 0.75,
                    "weak_boost_rate": 1.5
                }
            }"#,
        )
        .unwrap();
        DiarizationState {
            stamp: stamp.into(),
            slot_voice: vec![Some(0), None],
            cache: SpeakerCache::new(&config, vec![0.1, 0.2]),
        }
    }

    #[test]
    fn the_diarization_state_round_trips() {
        let dir = scratch("diarization");
        let backup = Backup::open_in(dir.clone(), ALL).unwrap();
        let state = diarization_state("diarization-int8-abc:step.int8.onnx");
        backup.save_diarization(&state);

        let read = read_diarization(&dir).unwrap();
        assert_eq!(read.stamp, state.stamp);
        assert_eq!(read.slot_voice, state.slot_voice);
        assert_eq!(read.cache.cached_rows(), state.cache.cached_rows());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_diarization_state_is_saved_with_the_transcript_part() {
        let dir = scratch("diarization-part");
        // metadata without text: no state, it only serves a transcript resume
        let metadata_only = Parts {
            metadata: true,
            ..Parts::default()
        };
        Backup::open_in(dir.clone(), metadata_only)
            .unwrap()
            .save_diarization(&diarization_state("s"));
        assert!(!dir.join(DIARIZATION).exists());
        // text on: saved, and deleted when the part is turned off
        Backup::open_in(dir.clone(), ALL)
            .unwrap()
            .save_diarization(&diarization_state("s"));
        assert!(dir.join(DIARIZATION).exists());
        let text_off = Parts {
            audio: true,
            metadata: true,
            ..Parts::default()
        };
        let _backup = Backup::open_in(dir.clone(), text_off).unwrap();
        assert!(!dir.join(DIARIZATION).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_backup_is_found_with_its_lines_and_progress() {
        let dir = scratch("found");
        let lines = vec![line(0, 0.0, 2.0, "bonjour"), line(1, 2.5, 4.0, "salut")];
        let mut backup = Backup::open_in(dir.clone(), ALL).unwrap();
        backup.add_audio(&[0.5; 16000]);
        backup.save(&lines, 1.0);

        let found = find_in(&dir).unwrap();
        assert_eq!(found.lines, 2);
        assert!(found.has_audio && found.has_text);
        // the metadata wins over the audio length and the last line
        assert_eq!(found.processed_secs, 1.0);
        assert_eq!(read_lines(&dir).unwrap(), lines);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_resumed_backup_appends_to_its_audio() {
        let dir = scratch("append");
        let parts = Parts {
            audio: true,
            ..Parts::default()
        };
        Backup::open_in(dir.clone(), parts)
            .unwrap()
            .add_audio(&[0.25; 8000]);
        // the first writer was dropped without finalize, like after a crash
        Backup::open_in(dir.clone(), parts)
            .unwrap()
            .add_audio(&[-0.25; 8000]);

        let mut reader = WavReader::open(dir.join(AUDIO)).unwrap();
        let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), 16000);
        assert!(samples[0] > 0 && samples[15999] < 0);
        // no metadata, no transcript: the audio tells how far the meeting went
        let found = find_in(&dir).unwrap();
        assert_eq!((found.processed_secs, found.has_text), (1.0, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_audio_kept_from_the_start_is_used_to_recognize_voices() {
        let dir = scratch("voices");
        let mut backup = Backup::open_in(dir.clone(), ALL).unwrap();
        backup.add_audio(&[0.5; 32000]);
        let lines = vec![line(0, 0.0, 2.0, "bonjour")];
        backup.save(&lines, 2.0);
        let metadata = read_metadata(&dir);
        assert_eq!(
            restored_in(&dir, lines.clone(), metadata).audio,
            Some(dir.join(AUDIO))
        );
        // audio turned on halfway: it does not start with the meeting
        backup.save(&lines, 10.0);
        assert_eq!(restored_in(&dir, lines, read_metadata(&dir)).audio, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_wall_clock_gap_is_written_as_silence() {
        let dir = scratch("silence");
        let mut backup = Backup::open_in(dir.clone(), ALL).unwrap();
        backup.add_audio(&[0.5; 8000]);
        backup.add_silence(2 * SAMPLE_RATE as usize + 100);
        backup.add_audio(&[-0.5; 8000]);
        let total = 8000 + 2 * SAMPLE_RATE as usize + 100 + 8000;
        let lines = vec![line(0, 0.0, 0.5, "bonjour")];
        backup.save(&lines, total as f64 / SAMPLE_RATE as f64);
        drop(backup); // finalize the WAV header

        let mut reader = WavReader::open(dir.join(AUDIO)).unwrap();
        let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), total);
        assert!(samples[..8000].iter().all(|&s| s > 0));
        assert!(samples[8000..total - 8000].iter().all(|&s| s == 0));
        assert!(samples[total - 8000..].iter().all(|&s| s < 0));
        // the audio stays 1:1 with the timeline: the whole meeting is there
        assert_eq!(
            restored_in(&dir, lines, read_metadata(&dir)).audio,
            Some(dir.join(AUDIO))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_metadata_the_last_line_tells_the_progress() {
        let dir = scratch("text_only");
        let parts = Parts {
            text: true,
            ..Parts::default()
        };
        Backup::open_in(dir.clone(), parts)
            .unwrap()
            .save(&[line(0, 0.0, 7.5, "bonjour")], 9.0);
        assert_eq!(find_in(&dir).unwrap().processed_secs, 7.5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_part_turned_off_is_deleted_and_an_empty_folder_is_no_backup() {
        let dir = scratch("turned_off");
        Backup::open_in(dir.clone(), ALL)
            .unwrap()
            .save(&[line(0, 0.0, 1.0, "bonjour")], 1.0);
        let audio_only = Parts {
            audio: true,
            ..Parts::default()
        };
        let _backup = Backup::open_in(dir.clone(), audio_only).unwrap();
        assert!(!dir.join(TEXT).exists() && !dir.join(METADATA).exists());
        // an audio file without samples is nothing to resume
        assert!(find_in(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
