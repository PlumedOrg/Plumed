//! Phone recording (pcm-s16) to text: buffering, resampling, chunked transcription.

use crate::audio::decoding_collector::DecodingCollector;
use crate::audio::helpers::resample;
use crate::audio::pipeline::{record_dictation, DictationAudio};
use crate::history::StepTrace;

const CHUNK_SAMPLES: usize = 960_000;
pub(crate) const MAX_SAMPLES: usize = 19_200_000;

/// Accumulate raw PCM bytes (Int16 LE) into the buffer.
/// Returns `true` if samples were added, `false` if the buffer is full.
pub fn accumulate_pcm(buffer: &mut Vec<i16>, payload: &[u8]) -> bool {
    accumulate_samples(
        buffer,
        payload
            .as_chunks::<2>()
            .0
            .iter()
            .map(|chunk| i16::from_le_bytes(*chunk)),
    )
}

/// Appends samples unless they would push the buffer past its cap.
/// Returns `true` if samples were added, `false` if the buffer is full.
pub fn accumulate_samples(
    buffer: &mut Vec<i16>,
    samples: impl ExactSizeIterator<Item = i16>,
) -> bool {
    if buffer.len() + samples.len() > MAX_SAMPLES {
        return false;
    }
    buffer.extend(samples);
    true
}

/// Convert the accumulated Int16 buffer to Vec<f32>, resampling if needed
pub(crate) fn finalize_buffer(buffer: Vec<i16>, source_sample_rate: u32) -> Vec<f32> {
    // Convert i16 to f32 (normalize to -1.0..1.0)
    let samples_f32: Vec<f32> = buffer
        .into_iter()
        .map(|s| s as f32 / i16::MAX as f32)
        .collect();

    // Resample to 16kHz if needed
    if source_sample_rate != 16000 {
        resample(&samples_f32, source_sample_rate as usize, 16000)
    } else {
        samples_f32
    }
}

fn split_into_chunks(buffer: Vec<i16>, source_sample_rate: u32) -> Vec<Vec<f32>> {
    buffer
        .chunks(CHUNK_SAMPLES)
        .map(|c| finalize_buffer(c.to_vec(), source_sample_rate))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum TranscribeError {
    #[error("model not available")]
    ModelUnavailable(#[source] anyhow::Error),
    #[error("transcription failed")]
    Failed(#[source] anyhow::Error),
}

/// Transcribes a phone recording (pcm-s16 at `sample_rate`), chunk by chunk,
/// and records it like a keyboard dictation (history, stats, usage statistics).
pub fn transcribe_pcm(
    app: &tauri::AppHandle,
    buffer: Vec<i16>,
    sample_rate: u32,
) -> Result<String, TranscribeError> {
    let started = std::time::Instant::now();
    let audio = DictationAudio::from_pcm16(buffer.len(), sample_rate);
    let chunks = split_into_chunks(buffer, sample_rate);
    crate::audio::preload_engine(app).map_err(TranscribeError::ModelUnavailable)?;
    let mut parts: Vec<String> = Vec::with_capacity(chunks.len());
    let mut part_steps = Vec::with_capacity(chunks.len());
    let mut collector = DecodingCollector::new(app);
    for samples in chunks {
        let mut trace = StepTrace::on();
        let text = crate::audio::pipeline::process_recording_from_samples(
            app,
            samples,
            &mut trace,
            &mut collector,
        )
        .map_err(TranscribeError::Failed)?;
        if !text.is_empty() {
            parts.push(text);
            part_steps.push(trace.into_steps());
        }
    }
    let text = parts.join(" ");
    let steps = crate::history::steps::join_parts(part_steps);
    record_dictation(
        app,
        &text,
        steps,
        collector.finish(),
        audio,
        started.elapsed(),
    );
    Ok(text)
}
