//! What the computer plays (a video call, a video...), mixed into the
//! microphone for the Réunion page's "Computer sound + microphone" source
//! (Plumed fork, written with Claude Code). The capture runs at the
//! microphone's rate and fills a `SystemMix` that the recorder's writer
//! thread adds to each microphone buffer:
//!
//! - Linux: `parec` on the monitor of the default output (PulseAudio and
//!   PipeWire both provide it);
//! - Windows and macOS 14.6+: cpal loopback, an input stream opened on the
//!   default output device.
//!
//! The microphone is the clock: a buffer of `n` microphone samples takes at
//! most `n` system samples (none when the computer is silent, WASAPI sends
//! nothing then), and the system audio never lags more than `MAX_LAG_SECS`.

use anyhow::Result;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;

const MAX_LAG_SECS: f32 = 1.0;

/// The system samples waiting to be mixed into the microphone.
#[derive(Clone)]
pub struct SystemMix {
    pending: Arc<Mutex<VecDeque<f32>>>,
    max_len: usize,
}

impl SystemMix {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            pending: Arc::default(),
            max_len: (sample_rate as f32 * MAX_LAG_SECS) as usize,
        }
    }

    fn push(&self, samples: &[f32]) {
        let mut pending = self.pending.lock();
        pending.extend(samples);
        let excess = pending.len().saturating_sub(self.max_len);
        pending.drain(..excess);
    }

    /// Adds the oldest system samples to `mic`, one per microphone sample.
    pub fn mix_into(&self, mic: &mut [f32]) {
        let mut pending = self.pending.lock();
        let used = mic.len().min(pending.len());
        for (sample, system) in mic.iter_mut().zip(pending.drain(..used)) {
            *sample = (*sample + system).clamp(-1.0, 1.0);
        }
    }
}

/// Stops the capture when dropped.
pub struct SystemCapture {
    #[cfg(target_os = "linux")]
    parec: std::process::Child,
    #[cfg(not(target_os = "linux"))]
    _stream: crate::audio::recorder::SendStream,
}

#[cfg(target_os = "linux")]
impl Drop for SystemCapture {
    fn drop(&mut self) {
        let _ = self.parec.kill();
        let _ = self.parec.wait();
    }
}

/// Starts capturing the computer's sound into `mix`, at `sample_rate`.
#[cfg(target_os = "linux")]
pub fn start(sample_rate: u32, mix: SystemMix) -> Result<SystemCapture> {
    use anyhow::Context;
    use std::io::Read;
    use std::process::{Command, Stdio};

    let mut parec = Command::new("parec")
        .args([
            "-d",
            "@DEFAULT_MONITOR@",
            "--format=float32le",
            "--channels=1",
            "--raw",
            "--latency-msec=50",
        ])
        .arg(format!("--rate={sample_rate}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("cannot run parec to capture the computer sound (install pulseaudio-utils)")?;
    let mut stdout = parec.stdout.take().context("parec has no output")?;
    std::thread::spawn(move || {
        let mut bytes = vec![0u8; 4096];
        let mut partial = Vec::new();
        let mut total = 0usize;
        while let Ok(n) = stdout.read(&mut bytes) {
            if n == 0 {
                break;
            }
            partial.extend_from_slice(&bytes[..n]);
            let whole = partial.len() / 4 * 4;
            let samples: Vec<f32> = partial[..whole]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            partial.drain(..whole);
            total += samples.len();
            mix.push(&samples);
        }
        if total == 0 {
            log::warn!("System audio: parec gave no sound");
        }
    });
    Ok(SystemCapture { parec })
}

/// Starts capturing the computer's sound into `mix`, at `sample_rate`.
#[cfg(not(target_os = "linux"))]
pub fn start(sample_rate: u32, mix: SystemMix) -> Result<SystemCapture> {
    use anyhow::Context;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let device = cpal::default_host()
        .default_output_device()
        .context("No audio output device")?;
    let config = device
        .default_output_config()
        .context("No output config available")?;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<f32>>();
    let stream = crate::audio::recorder::build_mono_input_stream(&device, &config, tx, || {})
        .context("cannot capture the computer sound")?;
    stream
        .play()
        .context("cannot start capturing the computer sound")?;
    let mut resampler = LinearResampler::new(config.sample_rate(), sample_rate);
    std::thread::spawn(move || {
        while let Ok(mono) = rx.recv() {
            mix.push(&resampler.process(&mono));
        }
    });
    Ok(SystemCapture {
        _stream: crate::audio::recorder::SendStream(Some(stream)),
    })
}

/// Streaming linear interpolation, enough for speech between the output
/// and microphone rates (usually equal, then nothing is done).
#[cfg_attr(target_os = "linux", allow(dead_code))]
struct LinearResampler {
    /// Input samples per output sample.
    step: f64,
    /// Position of the next output sample, in input samples from the start
    /// of the next block (-1 is `last`).
    pos: f64,
    last: f32,
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
impl LinearResampler {
    fn new(src_hz: u32, dst_hz: u32) -> Self {
        Self {
            step: src_hz as f64 / dst_hz as f64,
            pos: 0.0,
            last: 0.0,
        }
    }

    fn process(&mut self, input: &[f32]) -> Vec<f32> {
        if self.step == 1.0 || input.is_empty() {
            return input.to_vec();
        }
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 1);
        while self.pos <= (input.len() - 1) as f64 {
            let i = self.pos.floor();
            let frac = (self.pos - i) as f32;
            let i = i as isize;
            let a = if i < 0 { self.last } else { input[i as usize] };
            // at the last input sample, `frac` is 0
            let b = input.get((i + 1) as usize).copied().unwrap_or(a);
            out.push(a + (b - a) * frac);
            self.pos += self.step;
        }
        self.pos -= input.len() as f64;
        self.last = input[input.len() - 1];
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_microphone_takes_one_system_sample_each_and_the_lag_is_capped() {
        let mix = SystemMix::new(4); // at most 4 pending samples
        mix.push(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        let mut mic = vec![0.5, 0.5, 0.95];
        mix.mix_into(&mut mic);
        // the two oldest were dropped, the sum is clamped
        assert_eq!(mic, vec![0.8, 0.9, 1.0]);
        // one left: the rest of the microphone buffer is unchanged
        let mut mic = vec![0.0, -0.25];
        mix.mix_into(&mut mic);
        assert_eq!(mic, vec![0.6, -0.25]);
        let mut mic = vec![0.125];
        mix.mix_into(&mut mic);
        assert_eq!(mic, vec![0.125]);
    }

    #[test]
    fn resampling_in_blocks_matches_resampling_at_once() {
        let ramp: Vec<f32> = (0..480).map(|i| i as f32).collect();
        let whole = LinearResampler::new(48000, 16000).process(&ramp);
        assert_eq!(whole.len(), 160);
        assert_eq!(&whole[..3], &[0.0, 3.0, 6.0]);
        let mut split = LinearResampler::new(48000, 16000);
        let blocks: Vec<f32> = ramp.chunks(7).flat_map(|b| split.process(b)).collect();
        assert_eq!(blocks, whole);
        // upsampling interpolates across block edges
        let mut up = LinearResampler::new(1, 2);
        let out: Vec<f32> = [vec![0.0, 2.0], vec![4.0]]
            .iter()
            .flat_map(|b| up.process(b))
            .collect();
        assert_eq!(out, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(
            LinearResampler::new(44100, 44100).process(&[0.5]),
            vec![0.5]
        );
    }
}
