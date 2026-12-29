//! Runs a meeting: consumes the `ChunkJob`s of any audio source (microphone
//! `Chunker`, PhoneMic, file), feeds the new audio to the diarization and the
//! whole chunk to the speech engine, and emits the transcript lines.

use super::backup::{Backup, DiarizationState, Restored};
use super::session::MeetingCore;
use super::speakers::SpeakerTrack;
use super::transcript::Line;
use super::voices::VoiceTracker;
use super::words::{chunk_words, TimedWord};
use crate::audio::chunking::ChunkJob;
use crate::audio::hallucination_filter::is_hallucination;
use crate::audio::helpers::resample;
use crate::audio::pipeline::{
    pad_with_silence, shorten_pauses_if_enabled, slow_down_speed, with_engine,
    INFERENCE_SILENCE_PAD_SECS,
};
use crate::audio::time_stretch::time_stretch;
use crate::diarization::diarization::{DiarizationModel, SortformerStream, FRAME_SEC, SAMPLE_RATE};
use crate::diarization::voice::VoiceModel;
use crate::engine::transcription_engine::TranscriptionEngine;
use crate::engine::types::{ParakeetInferenceParams, TimestampGranularity};
use crate::model::catalog::{DIARIZATION, DIARIZATION_STEP, VOICE, VOICE_MODEL_FILE};
use anyhow::{anyhow, Result};
use log::{debug, error, info, warn};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::thread::JoinHandle;
use tauri::{AppHandle, Emitter};

/// Transcript lines that were added or grew, by index.
pub const LINES_EVENT: &str = "meeting-lines";
/// The whole transcript, after voices were merged.
pub const LINES_RESET_EVENT: &str = "meeting-lines-reset";
/// Seconds of meeting audio processed so far.
pub const PROGRESS_EVENT: &str = "meeting-progress";
/// A recording started (the sidebar locks Dicter and the Tutorial until idle).
pub const RUNNING_EVENT: &str = "meeting-running";
/// The recording ended and all its audio is transcribed.
pub const IDLE_EVENT: &str = "meeting-idle";
/// Plumed fork: the idle transcript was forgotten after an hour (retention).
pub const FORGOTTEN_EVENT: &str = "meeting-forgotten";
/// The wall-clock time of a timeline position, for the page's timestamps:
/// the backend inserts the real time between recordings in the timeline.
pub const ANCHOR_EVENT: &str = "meeting-anchor";

/// `meeting-anchor`: the clock time of a meeting timeline position.
#[derive(Serialize, Clone)]
pub struct WallAnchor {
    /// Seconds on the meeting timeline.
    pub audio_secs: f64,
    /// Unix milliseconds that `audio_secs` corresponds to.
    pub wall_ms: i64,
}

#[derive(Serialize, Clone)]
pub struct IndexedLine {
    pub index: usize,
    #[serde(flatten)]
    pub line: Line,
}

/// Shows a transcript line with the medical spelling fixes when they are on
/// (the only post-processing of a meeting). The transcript keeps the model's
/// words: a line still grows while the meeting goes on.
pub fn spelling(app: &AppHandle) -> impl Fn(&Line) -> Line {
    let fixes = crate::formatting_rules::load(app).is_ok_and(|s| s.built_in.medical_fixes);
    move |line: &Line| Line {
        text: if fixes {
            crate::medical::apply_medical_fixes(line.text.clone())
        } else {
            line.text.clone()
        },
        ..line.clone()
    }
}

/// One meeting, kept across its recordings: a new recording continues the
/// timeline and the speakers.
pub struct Meeting {
    pub core: MeetingCore,
    model: DiarizationModel,
    stream: SortformerStream,
    /// What identifies the diarization model, stamped into the backup.
    stamp: String,
    /// 16 kHz samples of meeting audio so far.
    timeline: usize,
    /// Diarization frames before this meeting's stream (a resumed backup).
    frame_offset: usize,
    /// None without the voice model: the speakers are then never merged.
    voices: Option<VoiceTracker<VoiceModel>>,
    backup: Option<Backup>,
}

impl Meeting {
    pub fn new(app: &AppHandle) -> Result<Self> {
        Self::open(app, None)
    }

    /// Continues a backed up transcript. The timeline goes on from a frame
    /// boundary near where it stopped. When the backup has a diarization
    /// state made with the same model, the speaker cache and the slot
    /// voices are restored, so the letters survive the restart; otherwise
    /// the speakers get new letters until their voices are recognized
    /// (which needs the voice model and the backed up audio).
    pub fn resume(app: &AppHandle, restored: Restored) -> Result<Self> {
        Self::open(app, Some(restored))
    }

    fn open(app: &AppHandle, restored: Option<Restored>) -> Result<Self> {
        let dir = crate::model::manager::auxiliary_dir(app, &DIARIZATION)
            .ok_or_else(|| anyhow!("the speaker diarization model is not downloaded"))?;
        let stamp = model_stamp(&dir, DIARIZATION_STEP);
        let model = DiarizationModel::load(&dir, DIARIZATION_STEP, None)?;
        let mut stream = model.stream();
        let num_speakers = model.config.num_speakers;
        let resumed = restored.is_some();
        let frame = restored
            .as_ref()
            .map_or(0, |r| (r.processed_secs / FRAME_SEC).round() as usize);
        let mut voices = voice_model(app).map(|m| VoiceTracker::new(m, num_speakers, frame));
        let mut core = MeetingCore::new(SpeakerTrack::new(num_speakers, FRAME_SEC));
        if let Some(restored) = restored {
            if let (Some(voices), Some(wav)) = (voices.as_mut(), &restored.audio) {
                // before the backup appends to the file
                voices.learn_voices(wav, &restored.lines);
            }
            // the backed up diarization state, when the model is unchanged:
            // the slots and their letters survive the restart
            let mut slot_voice = None;
            if let Some(state) = restored.diarization {
                let DiarizationState {
                    stamp: saved,
                    slot_voice: mapping,
                    cache,
                } = *state;
                if saved == stamp {
                    if stream.restore_cache(cache) {
                        slot_voice = Some(mapping);
                        info!("Meeting: diarization state restored, speaker letters kept");
                    } else {
                        warn!(
                            "Meeting: backed up diarization cache does not match the model, discarded"
                        );
                    }
                } else {
                    info!("Meeting: diarization model changed since the backup, letters restart");
                }
            }
            core.resume(restored.lines, frame, slot_voice);
        }
        Ok(Self {
            core,
            model,
            stream,
            stamp,
            timeline: (frame as f64 * FRAME_SEC * SAMPLE_RATE as f64).round() as usize,
            frame_offset: frame,
            voices,
            backup: Backup::open(app, resumed),
        })
    }

    pub fn processed_secs(&self) -> f64 {
        self.timeline as f64 / SAMPLE_RATE as f64
    }

    fn speaker_rows(&mut self, stream_finished: bool, audio: &[f32]) -> Result<()> {
        let frame = self.frame_offset + self.stream.frames_written();
        let rows = if stream_finished {
            // a clone settles the audio so far; the meeting may go on
            self.stream.clone().finish(&mut self.model.runner)?
        } else {
            self.stream.push(&mut self.model.runner, audio)?
        };
        self.push_rows(frame, &rows);
        Ok(())
    }

    /// The speaker rows at absolute frame `frame`: the core's speakers, the
    /// voice tracker, and the merges they trigger.
    fn push_rows(&mut self, frame: usize, rows: &[f32]) {
        self.core.add_speaker_probs(frame, rows);
        if let Some(voices) = self.voices.as_mut() {
            for found in voices.add_rows(frame, rows) {
                if let Some((from, into)) = self.core.link(found) {
                    info!("Meeting: speaker {from} has the voice of speaker {into}, merged");
                    voices.merged(from, into);
                }
            }
        }
    }

    /// Transcribes one chunk and places its words on the meeting timeline.
    fn transcribe_words(
        app: &AppHandle,
        audio: Vec<f32>,
        chunk_start: f64,
    ) -> Result<Vec<TimedWord>> {
        let speed = slow_down_speed(app);
        // the diarization above keeps the original audio, only the
        // transcription hears the shortened pauses
        let (shortened, cuts) = shorten_pauses_if_enabled(app, audio);
        let input = pad_with_silence(&time_stretch(&shortened, speed), SAMPLE_RATE as u32);
        let params = ParakeetInferenceParams {
            timestamp_granularity: TimestampGranularity::Word,
            ..Default::default()
        };
        let result = with_engine(app, |engine| engine.transcribe_samples(input, Some(params)))?
            .map_err(|e| anyhow!("transcription failed: {e}"))?;
        if is_hallucination(&result.word_confidences) {
            return Ok(Vec::new());
        }
        Ok(chunk_words(
            &result.segments,
            chunk_start,
            INFERENCE_SILENCE_PAD_SECS as f64,
            speed as f64,
            &cuts,
        ))
    }

    fn add_chunk(
        &mut self,
        app: &AppHandle,
        samples: Vec<f32>,
        sample_rate: u32,
        overlap_prefix: usize,
        tail_final: bool,
    ) -> Result<()> {
        let audio = if sample_rate as usize == SAMPLE_RATE {
            samples
        } else {
            resample(&samples, sample_rate as usize, SAMPLE_RATE)
        };
        let overlap = (overlap_prefix * SAMPLE_RATE / sample_rate.max(1) as usize).min(audio.len());
        let chunk_start = self.timeline.saturating_sub(overlap) as f64 / SAMPLE_RATE as f64;
        if let Some(voices) = self.voices.as_mut() {
            voices.add_audio(&audio[overlap..]);
        }
        self.speaker_rows(false, &audio[overlap..])?;
        if let Some(backup) = self.backup.as_mut() {
            backup.add_audio(&audio[overlap..]);
        }
        self.timeline += audio.len() - overlap;

        // silence makes the model invent words, so it is not transcribed
        let words = match crate::audio::silence_gate::is_silent(&audio) {
            true => Vec::new(),
            false => Self::transcribe_words(app, audio, chunk_start)?,
        };
        debug!("Meeting chunk at {chunk_start:.1}s: {} words", words.len());
        self.core.add_chunk(
            words,
            chunk_start,
            self.processed_secs(),
            overlap as f64 / SAMPLE_RATE as f64,
            tail_final,
        );
        Ok(())
    }

    /// The current recording ended: settle every word heard so far.
    fn pause(&mut self) -> Result<()> {
        self.speaker_rows(true, &[])?;
        self.core.finish();
        Ok(())
    }

    /// Inserts `secs` of wall-clock time without audio (between two
    /// recordings): the timeline jumps by the real time passed, the
    /// diarization starts a fresh stream that keeps the speaker cache (the
    /// slots survive), and the gap gets silence rows so the next rows land
    /// at their absolute frame. The backup audio gets the silence too, so
    /// it stays 1:1 with the timeline.
    fn advance_gap(&mut self, secs: f64) -> Result<()> {
        // settle the audio heard so far on the stream itself: the gap ends
        // this stretch, and every pre-gap row must be out before the frames
        // jump
        let frame = self.frame_offset + self.stream.frames_written();
        let rows = self.stream.finish(&mut self.model.runner)?;
        self.push_rows(frame, &rows);
        let settled_end = self.core.covered_frame();
        self.stream = self.stream.after_gap();
        let before = self.timeline;
        let (timeline, frame) = after_gap_timeline(before, secs, settled_end);
        self.timeline = timeline;
        self.frame_offset = frame;
        self.core.fill_silence_to(frame);
        if let Some(voices) = self.voices.as_mut() {
            voices.add_gap(self.timeline, frame);
        }
        if let Some(backup) = self.backup.as_mut() {
            backup.add_silence(self.timeline - before);
        }
        Ok(())
    }

    fn emit_released(&mut self, app: &AppHandle) {
        let changed = self.core.release();
        if self.core.take_relabeled() {
            let lines: Vec<Line> = self
                .core
                .transcript
                .lines
                .iter()
                .map(spelling(app))
                .collect();
            let _ = app.emit(LINES_RESET_EVENT, lines);
        } else if !changed.is_empty() {
            let spell = spelling(app);
            let lines: Vec<IndexedLine> = changed
                .into_iter()
                .map(|index| IndexedLine {
                    index,
                    line: spell(&self.core.transcript.lines[index]),
                })
                .collect();
            let _ = app.emit(LINES_EVENT, lines);
        }
        if let Some(backup) = &self.backup {
            backup.save(&self.core.transcript.lines, self.processed_secs());
            backup.save_diarization(&DiarizationState {
                stamp: self.stamp.clone(),
                slot_voice: self.core.slot_voice().to_vec(),
                cache: self.stream.cache_snapshot(),
            });
        }
        let _ = app.emit(PROGRESS_EVENT, self.processed_secs());
    }
}

/// The timeline (16 kHz samples) and absolute frame after a wall-clock gap:
/// the timeline jumps by the gap, snapped to a frame boundary so rows and
/// word times stay aligned (see `Meeting::open`), and never before the rows
/// already received (`settled_end`).
fn after_gap_timeline(timeline: usize, gap_secs: f64, settled_end: usize) -> (usize, usize) {
    let gap_samples = (gap_secs * SAMPLE_RATE as f64).round() as usize;
    let frame = (((timeline + gap_samples) as f64 / SAMPLE_RATE as f64 / FRAME_SEC).round()
        as usize)
        .max(settled_end);
    (
        (frame as f64 * FRAME_SEC * SAMPLE_RATE as f64).round() as usize,
        frame,
    )
}

/// What identifies the diarization model a speaker cache was built with:
/// its folder (the pinned revision) and the step graph. A backup made with
/// another model keeps neither its cache nor its slot voices.
fn model_stamp(dir: &std::path::Path, step_file: &str) -> String {
    let folder = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.to_string_lossy().into_owned());
    format!("{folder}:{step_file}")
}

/// The voice model, when downloaded and loadable.
fn voice_model(app: &AppHandle) -> Option<VoiceModel> {
    let Some(dir) = crate::model::manager::auxiliary_dir(app, &VOICE) else {
        info!("Meeting: no voice model, speakers will not be merged");
        return None;
    };
    VoiceModel::load(&dir.join(VOICE_MODEL_FILE))
        .map_err(|e| warn!("Meeting: voice model not loaded: {e:#}"))
        .ok()
}

/// Processes the chunks of one recording until `Finalize` or until every
/// sender is gone, then settles the transcript.
pub fn spawn(
    app: AppHandle,
    rx: Receiver<ChunkJob>,
    meeting: Arc<Mutex<Meeting>>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for job in rx.iter() {
            let mut meeting = meeting.lock();
            match job {
                ChunkJob::Audio {
                    samples,
                    sample_rate,
                    overlap_prefix,
                    tail_final,
                    ..
                } => {
                    if let Err(e) =
                        meeting.add_chunk(&app, samples, sample_rate, overlap_prefix, tail_final)
                    {
                        error!("Meeting chunk failed: {e:#}");
                    }
                    meeting.emit_released(&app);
                }
                ChunkJob::Gap { secs, wall_ms } => {
                    if secs > 0.0 {
                        if let Err(e) = meeting.advance_gap(secs) {
                            error!("Meeting gap failed: {e:#}");
                        }
                    }
                    // the page's wall-clock timestamps re-sync here
                    let _ = app.emit(
                        ANCHOR_EVENT,
                        WallAnchor {
                            audio_secs: meeting.processed_secs(),
                            wall_ms,
                        },
                    );
                    meeting.emit_released(&app);
                }
                ChunkJob::Finalize => break,
            }
        }
        let mut meeting = meeting.lock();
        if let Err(e) = meeting.pause() {
            error!("Meeting pause failed: {e:#}");
        }
        meeting.emit_released(&app);
        // The recording is fully transcribed: give the freed buffers back.
        crate::utils::memory::release_freed_memory();
        let _ = app.emit(IDLE_EVENT, ());
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_stamp_names_the_folder_and_the_step_graph() {
        let stamp = model_stamp(
            std::path::Path::new("/models/diarization-int8-dc7ddd23a224"),
            "step.int8.onnx",
        );
        assert_eq!(stamp, "diarization-int8-dc7ddd23a224:step.int8.onnx");
    }

    #[test]
    fn a_gap_jumps_the_timeline_to_a_frame_boundary() {
        // 10 s of audio, a 5 s gap: the timeline lands on 15 s, frame 1500
        let (timeline, frame) = after_gap_timeline(10 * SAMPLE_RATE, 5.0, 0);
        assert_eq!((timeline, frame), (15 * SAMPLE_RATE, 1500));
    }

    #[test]
    fn a_gap_never_goes_back_before_the_rows_received() {
        // the settled stream ends one padding row past the audio (frame 1001
        // for 10 s): even a tiny gap starts the new stream after it
        let (timeline, frame) = after_gap_timeline(10 * SAMPLE_RATE, 0.001, 1001);
        assert_eq!(frame, 1001);
        assert_eq!(timeline, 1001 * 160);
    }

    #[test]
    fn a_gap_snaps_the_timeline_to_the_frame_grid() {
        // 10.003 s of audio and a 5 s gap: 15.003 s is not on the 10 ms grid,
        // the timeline snaps to the nearest frame (15.00 s, frame 1500)
        let (timeline, frame) = after_gap_timeline(10 * SAMPLE_RATE + 48, 5.0, 0);
        assert_eq!((timeline, frame), (15 * SAMPLE_RATE, 1500));
    }
}
