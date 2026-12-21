use crate::audio::chunking::{chunk_all, ChunkPipeline, ChunkText};
use crate::audio::clean_recording::{clean_transcription, has_speech};
use crate::audio::decoding_collector::DecodingCollector;
use crate::audio::hallucination_filter::is_hallucination;
use crate::audio::helpers::{read_wav_mono_native, resample};
use crate::audio::model_exclamation::soften_exclamations;
use crate::audio::repeated_determiners::collapse_repeated_determiners;
use crate::audio::short_context;
use crate::audio::types::AudioState;
use crate::dictionary::{correct_transcription, sync_boost_words, Dictionary};
use crate::engine::decoding_details::DecodingDetails;
use crate::engine::engine::FRAME_SECS;
use crate::engine::transcription_engine::{TranscriptionEngine, TranscriptionResult};
use crate::engine::ParakeetEngine;
use crate::formatting_rules;
use crate::history::{self, DictationDecoding, PipelineStep, StepText, StepTrace};
use crate::stats;
use anyhow::Result;
use log::{debug, error, trace, warn};
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub enum ChunkOutcome {
    Text { cleaned: String, corrected: String },
    Empty,
    Failed,
}

pub(crate) const INFERENCE_SILENCE_PAD_SECS: f32 = 0.25;

pub(crate) fn pad_with_silence(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    let silence = vec![0.0; (INFERENCE_SILENCE_PAD_SECS * sample_rate as f32) as usize];
    let mut padded = Vec::with_capacity(samples.len() + silence.len() * 2);
    padded.extend_from_slice(&silence);
    padded.extend_from_slice(samples);
    padded.extend_from_slice(&silence);
    padded
}

/// Transcribes one chunk with a fresh decoder state. With `use_context`, a short
/// chunk is transcribed again behind the previous dictation (see short_context).
/// Plumed: the decoding details go to `collector` when it takes this chunk.
pub fn process_chunk(
    app: &AppHandle,
    samples: Vec<f32>,
    sample_rate: u32,
    use_context: bool,
    collector: &mut DecodingCollector,
) -> ChunkOutcome {
    let chunk_secs = samples.len() as f32 / sample_rate.max(1) as f32;
    let record_details = collector.begin(chunk_secs);
    // 1. Resample to 16 kHz if needed
    let resampled = if sample_rate != 16000 {
        resample(&samples, sample_rate as usize, 16000)
    } else {
        samples
    };
    if resampled.is_empty() || crate::audio::silence_gate::is_silent(&resampled) {
        return ChunkOutcome::Empty;
    }
    let resampled = prepare_for_transcription(app, resampled);
    let padded = pad_with_silence(&resampled, 16000);

    let dictionary = app.state::<Dictionary>().get();
    let state = app.state::<AudioState>();
    if let Err(e) = crate::audio::preload_engine(app) {
        error!("Chunk transcription: engine not available: {}", e);
        return ChunkOutcome::Failed;
    }

    let mut engine_guard = state.engine.lock();
    let Some(engine) = engine_guard.as_mut() else {
        return ChunkOutcome::Failed;
    };

    // 2. Sync dictionary boost words
    sync_boost_words(engine, &dictionary);

    // 3. Transcribe
    engine.record_decoding_details(record_details);
    let transcribed = engine.transcribe_samples(padded, None);
    let mut details = engine.take_decoding_details();
    let transcribed = match (use_context, transcribed) {
        (true, Ok(result)) => {
            let (result, context_details) = with_short_context(engine, &state, &resampled, result);
            if !result.text.trim().is_empty() {
                short_context::remember(&state.short_context, &resampled);
            }
            if context_details.is_some() {
                details = context_details;
            }
            Ok(result)
        }
        (_, other) => other,
    };
    engine.record_decoding_details(false);
    let hallucination = transcribed
        .as_ref()
        .is_ok_and(|result| is_hallucination(&result.word_confidences));
    if let Some(mut details) = details {
        details.hallucination = hallucination;
        collector.push(chunk_secs, details);
    }
    match transcribed {
        Ok(result) => {
            let trimmed = result.text.trim();
            if trimmed.is_empty() || hallucination {
                ChunkOutcome::Empty
            } else {
                // 4. Dictionary correction
                let corrected =
                    correct_transcription(trimmed, &dictionary, &result.word_confidences);
                if log::log_enabled!(log::Level::Trace) {
                    let confidences = crate::dictionary::confidence_map(&result.word_confidences);
                    for candidate in crate::dictionary::fuzzy_correction_candidates(
                        trimmed,
                        &dictionary,
                        &confidences,
                    ) {
                        trace!("FZCAND {}", candidate);
                    }
                }
                ChunkOutcome::Text {
                    cleaned: trimmed.to_string(),
                    corrected,
                }
            }
        }
        Err(e) => {
            error!("Chunk transcription failed: {}", e);
            ChunkOutcome::Failed
        }
    }
}

/// Re-transcribes a short chunk behind the remembered context and keeps the words
/// after the gap. Falls back to the isolated result when that yields nothing.
/// Plumed: also returns the decoding details of the context pass when its
/// result is the one kept (and details are recorded).
fn with_short_context(
    engine: &mut ParakeetEngine,
    state: &AudioState,
    speech: &[f32],
    isolated: TranscriptionResult,
) -> (TranscriptionResult, Option<DecodingDetails>) {
    if !short_context::is_short(speech.len(), &isolated.text) {
        return (isolated, None);
    }
    let Some(context) = state.short_context.lock().get(std::time::Instant::now()) else {
        return (isolated, None);
    };
    let (input, cut_secs) = short_context::build_input(&context, speech);
    let transcribed = engine.transcribe_samples_from(input, cut_secs);
    let details = engine.take_decoding_details();
    match transcribed {
        Ok(result) if !result.text.trim().is_empty() => {
            debug!(
                "Short dictation context: {} words isolated, {} words with context",
                isolated.text.split_whitespace().count(),
                result.text.split_whitespace().count()
            );
            let details = details.map(|mut details| {
                details.mark_context(cut_secs, FRAME_SECS);
                details
            });
            (result, details)
        }
        Ok(_) => (isolated, None),
        Err(e) => {
            warn!("Short dictation context pass failed: {}", e);
            (isolated, None)
        }
    }
}

/// Post-processes the concatenated chunks at the end of transcription,
/// recording the text after each step in `trace` (Plumed).
/// Keep the step order described in the website page website/src/content/docs/docs/fonctionnalites/corrections.md in sync.
pub fn post_process_chunks(app: &AppHandle, chunks: ChunkText, trace: &mut StepTrace) -> String {
    let accumulated = chunks.corrected;
    // The caller took `chunks.decoding` for the history.
    if !has_speech(&accumulated) {
        return String::new();
    }
    trace.record(PipelineStep::Recognition, &chunks.recognized);
    trace.record(PipelineStep::Dictionary, &accumulated);

    // 5. Clean transcription (dedup repeats, optional hesitation removal)
    let text = clean_accumulated(app, &accumulated);
    trace.record(PipelineStep::CleanUp, &text);
    // 6. Apply formatting rules
    apply_formatting_rules(app, text, trace)
}

pub fn transcribe_file_chunked(app: &AppHandle, file_path: &Path) -> Result<String> {
    let (samples, sample_rate) = read_wav_mono_native(file_path)?;
    transcribe_samples_chunked(app, &samples, sample_rate)
}

/// Transcribes mono samples headlessly (CLI `transcribe`, local API) with the
/// same chunking and post-processing as a dictation, without touching the
/// history, the stats or a live dictation.
pub fn transcribe_samples_chunked(
    app: &AppHandle,
    samples: &[f32],
    sample_rate: u32,
) -> Result<String> {
    transcribe_samples_traced(app, samples, sample_rate, &mut StepTrace::off(), false)
        .map(|(text, _)| text)
}

/// Plumed fork (written with Claude Code): an audio file of any format
/// (Accueil "audio file" source) transcribed and corrected like a dictation,
/// then kept in the history.
pub fn transcribe_file_as_dictation(app: &AppHandle, file_path: &Path) -> Result<String> {
    let decoder = crate::audio::helpers::open_audio_file(file_path)?;
    let sample_rate = rodio::Source::sample_rate(&decoder).get();
    let samples: Vec<f32> = crate::audio::helpers::mono_blocks(decoder, 1)
        .flatten()
        .collect();
    let started = std::time::Instant::now();
    let mut trace = StepTrace::on();
    let (text, decoding) = transcribe_samples_traced(app, &samples, sample_rate, &mut trace, true)?;
    record_dictation(
        app,
        &text,
        trace.into_steps(),
        decoding,
        DictationAudio::from_pcm16(samples.len(), sample_rate),
        started.elapsed(),
    );
    Ok(text)
}

/// Plumed: `details` asks for the decoding details (when the setting is on).
fn transcribe_samples_traced(
    app: &AppHandle,
    samples: &[f32],
    sample_rate: u32,
    trace: &mut StepTrace,
    details: bool,
) -> Result<(String, Option<DictationDecoding>)> {
    if samples.is_empty() {
        return Err(anyhow::anyhow!("Audio file contains no samples"));
    }

    let pipeline = ChunkPipeline::start_headless(app, details);
    chunk_all(pipeline.sender(), samples, sample_rate);
    let mut chunks = pipeline.finalize();
    let decoding = chunks.decoding.take();

    let text = post_process_chunks(app, chunks, trace).trim().to_string();
    Ok((text, decoding))
}

fn clean_accumulated(app: &AppHandle, accumulated: &str) -> String {
    let remove_hesitations = crate::settings::load_settings(app).remove_hesitations;
    let cleaned = clean_transcription(accumulated, remove_hesitations);
    // Plumed fork: hesitating repeats determiners ("du du foie").
    let cleaned = if remove_hesitations {
        collapse_repeated_determiners(&cleaned)
    } else {
        cleaned
    };
    // Plumed fork: an exclamation mark here comes from the model, never from
    // a dictation rule (they run later), so it is softened.
    soften_exclamations(&cleaned)
}

fn apply_dictionary_correction(
    app: &AppHandle,
    text: String,
    word_confidences: &[(String, f32)],
) -> Result<String> {
    let dictionary = app.state::<Dictionary>().get();
    Ok(correct_transcription(&text, &dictionary, word_confidences))
}

fn apply_formatting_rules(app: &AppHandle, text: String, trace: &mut StepTrace) -> String {
    match formatting_rules::load(app) {
        Ok(settings) => {
            let text = formatting_rules::apply_formatting_traced(text, &settings, trace);
            // Plumed: 7. grammar, so it sees the final spelling
            let text = crate::grammar::apply_traced(app, text, settings.built_in.grammar, trace);
            // Plumed: drug names after grammar (which would not know "Doliprane®"),
            // before the templates, whose text is inserted as written
            let built_in = &settings.built_in;
            let text =
                crate::medical::apply_drug_names(text, built_in.dci_capitals, built_in.brand_dci);
            trace.record(PipelineStep::DrugNames, &text);
            // Plumed: 8. text templates, last, so their text is inserted as written
            let text = crate::medical::apply_text_templates(text);
            trace.record(PipelineStep::Templates, &text);
            text
        }
        Err(e) => {
            warn!("Failed to load formatting rules: {}. Skipping.", e);
            text
        }
    }
}

/// Length and size of the audio behind a finished dictation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DictationAudio {
    pub seconds: f64,
    pub bytes: u64,
}

impl DictationAudio {
    /// Duration and size of a WAV file, zeros when unreadable.
    pub fn from_wav(file_path: &Path) -> Self {
        Self {
            seconds: crate::audio::helpers::wav_duration_secs(file_path),
            bytes: std::fs::metadata(file_path).map(|m| m.len()).unwrap_or(0),
        }
    }

    /// A mono 16-bit PCM recording of `samples` samples at `sample_rate` Hz.
    pub fn from_pcm16(samples: usize, sample_rate: u32) -> Self {
        let seconds = match sample_rate {
            0 => 0.0,
            rate => samples as f64 / rate as f64,
        };
        Self {
            seconds,
            bytes: samples as u64 * 2,
        }
    }
}

/// Single entry point for a finished dictation, whatever its source (keyboard
/// shortcut or PhoneMic): adds it to the history, the stats and the usage
/// statistics. Empty texts are not recorded. `steps` is the text after each
/// processing step and `decoding` the decoding details, kept with the history
/// entry.
pub fn record_dictation(
    app: &AppHandle,
    text: &str,
    steps: Vec<StepText>,
    decoding: Option<DictationDecoding>,
    audio: DictationAudio,
    processing: Duration,
) {
    if text.trim().is_empty() {
        return;
    }
    if let Err(e) = history::add_transcription(app, text.to_string(), steps, decoding) {
        error!("Failed to save to history: {}", e);
    }
    let word_count = text.split_whitespace().count() as u64;
    if let Err(e) = stats::add_transcription_session(app, word_count, audio.seconds, audio.bytes) {
        error!("Failed to save stats session: {}", e);
    }
    crate::telemetry::record_transcription(
        app,
        crate::telemetry::Source::Dictation,
        audio.seconds,
        text,
        processing,
    );
}

/// Process a recording from raw samples (no WAV file), used by the remote mic.
/// Bypasses file I/O and enters the pipeline directly from PCM samples.
/// Records the text after each step in `trace` and the decoding details in
/// `collector` (Plumed).
pub fn process_recording_from_samples(
    app: &AppHandle,
    samples: Vec<f32>,
    trace: &mut StepTrace,
    collector: &mut DecodingCollector,
) -> Result<String> {
    let secs = samples.len() as f32 / 16000.0;
    let record_details = collector.begin(secs);
    if crate::audio::silence_gate::is_silent(&samples) {
        return Ok(String::new());
    }
    // 1. Transcribe directly from samples
    let (result, details) =
        transcribe_samples_direct(app, prepare_for_transcription(app, samples), record_details)?;
    let hallucination = is_hallucination(&result.word_confidences);
    if let Some(mut details) = details {
        details.hallucination = hallucination;
        collector.push(secs, details);
    }
    if hallucination {
        return Ok(String::new());
    }
    let raw_text = result.text;
    crate::utils::memory::release_freed_memory();

    if !has_speech(&raw_text) {
        return Ok(String::new());
    }
    trace.record(PipelineStep::Recognition, &raw_text);

    // 2. Deduplicate repeated words
    let text = clean_accumulated(app, &raw_text);
    trace.record(PipelineStep::CleanUp, &text);

    // 3. Dictionary correction
    let text = apply_dictionary_correction(app, text, &result.word_confidences)?;
    trace.record(PipelineStep::Dictionary, &text);

    // 4. Formatting rules
    // The caller records the whole recording once (see record_dictation).
    Ok(apply_formatting_rules(app, text, trace))
}

/// Plumed fork: playback speed of the "audio speed" setting (1 is the normal speed).
pub(crate) fn slow_down_speed(app: &AppHandle) -> f32 {
    crate::audio::time_stretch::speed_from_percent(
        crate::settings::load_settings(app).audio_speed_percent,
    )
}

/// Plumed fork: shortens long pauses when the setting is on (the map puts
/// times back on the original timeline, empty when nothing was cut).
pub(crate) fn shorten_pauses_if_enabled(
    app: &AppHandle,
    samples: Vec<f32>,
) -> (Vec<f32>, crate::audio::pause_shortening::CutMap) {
    if !crate::settings::load_settings(app).shorten_pauses {
        return (samples, Default::default());
    }
    let (shortened, cuts) = crate::audio::pause_shortening::shorten_pauses(&samples);
    if !cuts.is_empty() {
        debug!(
            "Shortened pauses: {:.1} s of silence removed",
            cuts.removed_samples() as f32 / 16_000.0
        );
    }
    (shortened, cuts)
}

/// Plumed fork: 16 kHz samples as the final transcription hears them: long
/// pauses shortened, then the "audio speed" setting applied.
fn prepare_for_transcription(app: &AppHandle, samples: Vec<f32>) -> Vec<f32> {
    let (samples, _) = shorten_pauses_if_enabled(app, samples);
    let speed = slow_down_speed(app);
    if speed == 1.0 {
        return samples;
    }
    debug!(
        "Slowing down {} samples before transcription",
        samples.len()
    );
    crate::audio::time_stretch::time_stretch(&samples, speed)
}

/// Runs `f` on the loaded engine, loading it if needed, with the dictionary
/// boost words synced (Plumed: shared with the meeting transcription).
pub(crate) fn with_engine<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut ParakeetEngine) -> T,
) -> Result<T> {
    crate::audio::preload_engine(app)?;
    let state = app.state::<AudioState>();
    let mut engine_guard = state.engine.lock();
    let engine = engine_guard
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("Engine not loaded"))?;
    sync_boost_words(engine, &app.state::<Dictionary>().get());
    Ok(f(engine))
}

fn transcribe_samples_direct(
    app: &AppHandle,
    samples: Vec<f32>,
    record_details: bool,
) -> Result<(TranscriptionResult, Option<DecodingDetails>)> {
    let _ = app.emit("transcription-processing-start", ());
    let result = with_engine(app, |engine| {
        engine.record_decoding_details(record_details);
        let result = engine.transcribe_samples(samples, None);
        let details = engine.take_decoding_details();
        engine.record_decoding_details(false);
        result.map(|result| (result, details))
    });
    let _ = app.emit("transcription-processing-end", ());
    result?.map_err(|e| anyhow::anyhow!("Transcription failed: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 16000;

    #[test]
    fn pcm16_dictation_audio_is_measured_from_the_sample_count() {
        assert_eq!(
            DictationAudio::from_pcm16(48_000 * 3, 48_000),
            DictationAudio {
                seconds: 3.0,
                bytes: 288_000
            }
        );
        assert_eq!(DictationAudio::from_pcm16(100, 0).seconds, 0.0);
    }

    #[test]
    fn should_add_a_quarter_second_of_silence_at_both_ends() {
        let speech = vec![0.1; SR as usize];
        let padded = pad_with_silence(&speech, SR);

        let pad = SR as usize / 4;
        assert_eq!(padded.len(), speech.len() + pad * 2);
        assert!(padded[..pad].iter().all(|s| *s == 0.0));
        assert_eq!(&padded[pad..pad + speech.len()], &speech[..]);
        assert!(padded[pad + speech.len()..].iter().all(|s| *s == 0.0));
    }
}
