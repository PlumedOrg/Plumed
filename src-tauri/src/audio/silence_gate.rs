// Plumed fork (written with Claude Code): skips transcription when a recording
// holds no sound at all. Fed silence or a faint noise floor, the model makes
// up short English words ("Thank you.", "Yeah", "Oh."), even on pure digital
// silence. Only near silent input is gated: breaths, clicks or a loud fan are
// louder than many quiet voices, so they still go to the model.

use crate::audio::pause_shortening::band_energies;
use log::debug;

/// A recording whose loudest frames stay below this level (dBFS, speech band,
/// 20 ms frames) holds no speech. Quiet real dictations measured about
/// -24 dBFS; a muted microphone or a quiet room is under -60.
const SILENCE_DB: f32 = -55.0;
/// The level is the one of the 5th loudest frame (100 ms of sound in all), so
/// a single click does not open the gate.
const LOUD_FRAMES: usize = 5;

/// Whether 16 kHz `samples` are too quiet to hold speech.
pub fn is_silent(samples: &[f32]) -> bool {
    let mut energies = band_energies(samples);
    if energies.is_empty() {
        return true;
    }
    energies.sort_by(|a, b| b.total_cmp(a));
    let level = energies[LOUD_FRAMES.min(energies.len()) - 1];
    let silent = level < SILENCE_DB;
    if silent {
        debug!("Silence gate: loudest frames at {level:.0} dBFS, not transcribed");
    }
    silent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::pause_shortening::tests::{noise, secs, speech};

    /// A 1 kHz tone of peak `amp`.
    fn tone(len: usize, amp: f32) -> Vec<f32> {
        (0..len)
            .map(|i| amp * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 16_000.0).sin())
            .collect()
    }

    #[test]
    fn digital_silence_is_gated() {
        assert!(is_silent(&[]));
        assert!(is_silent(&vec![0.0; secs(1.0)]));
    }

    #[test]
    fn a_faint_noise_floor_is_gated() {
        let mut seed = 3;
        assert!(is_silent(&noise(secs(2.0), 0.001, &mut seed)));
    }

    #[test]
    fn a_click_in_silence_is_gated() {
        let mut clip = vec![0.0; secs(1.0)];
        clip[secs(0.5)..secs(0.5) + 320].copy_from_slice(&tone(320, 0.5));
        assert!(is_silent(&clip));
    }

    #[test]
    fn speech_passes() {
        let mut seed = 3;
        assert!(!is_silent(&speech(secs(1.0), &mut seed)));
    }

    #[test]
    fn a_quiet_voice_passes() {
        // peak 0.01 is -40 dBFS, far quieter than the quietest real dictation
        let mut clip = vec![0.0; secs(1.0)];
        clip.extend(tone(secs(0.2), 0.01));
        clip.extend(vec![0.0; secs(1.0)]);
        assert!(!is_silent(&clip));
    }
}
