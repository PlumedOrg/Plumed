// Plumed fork (written with Claude Code): shortens long pauses before final
// transcription, so a speaker who stops to think for 5 s is heard with a 1 s
// pause. Silence is found on the speech band only (300 to 3400 Hz), so a
// fan's hum or a low rumble does not count as speech, and the threshold comes
// from the whole recording, so one that starts with silence is handled like
// any other. The kept margins around speech are wide enough (0.5 s each side
// of a cut) that no word start or end is eaten.

/// Samples per second of the audio this module works on.
const RATE: usize = 16_000;
/// Analysis frame: 20 ms.
const FRAME: usize = RATE / 50;
/// A pause between two words is kept up to this length.
pub const MAX_PAUSE_SECS: f32 = 1.0;
/// Silence kept before the first word and after the last one.
const EDGE_KEEP_SECS: f32 = 0.5;
/// Linear crossfade over each cut, so it makes no click.
const CROSSFADE: usize = RATE / 100;
/// Below this spread between the quiet and the loud frames (in dB), the
/// recording is all noise or all speech: nothing is cut.
const MIN_DYNAMIC_DB: f32 = 12.0;
/// The silence threshold sits this fraction of the way from the noise floor
/// to the speech level (in dB).
const THRESHOLD_FRACTION: f32 = 0.3;
/// Speech bursts shorter than this inside a silence (a click, a breath) do
/// not split it.
const MIN_SPEECH_FRAMES: usize = 3;

/// One cut: `removed` input samples were dropped at output sample `at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub at: usize,
    pub removed: usize,
}

/// Where the shortened audio came from, to put times back on the original
/// timeline (Réunion timestamps).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CutMap {
    cuts: Vec<Cut>,
}

impl CutMap {
    pub(crate) fn from_cuts(cuts: Vec<Cut>) -> Self {
        Self { cuts }
    }

    /// Input sample for output sample `out`: a sample right at a cut maps to
    /// after the removed part.
    pub fn to_input(&self, out: usize) -> usize {
        out + self
            .cuts
            .iter()
            .take_while(|c| c.at <= out)
            .map(|c| c.removed)
            .sum::<usize>()
    }

    /// Same as `to_input`, in seconds.
    pub fn to_input_secs(&self, out_secs: f32) -> f32 {
        let out = (out_secs.max(0.0) * RATE as f32).round() as usize;
        let shift = self.to_input(out) - out;
        out_secs + shift as f32 / RATE as f32
    }

    pub fn removed_samples(&self) -> usize {
        self.cuts.iter().map(|c| c.removed).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.cuts.is_empty()
    }
}

/// Returns `samples` (16 kHz mono) with pauses longer than `MAX_PAUSE_SECS`
/// shortened to it, leading and trailing silence shortened to
/// `EDGE_KEEP_SECS`, and the map of the cuts.
pub fn shorten_pauses(samples: &[f32]) -> (Vec<f32>, CutMap) {
    let silent = silent_frames(samples);
    let ranges = cut_ranges(&silent, samples.len());
    apply_cuts(samples, &ranges)
}

/// RBJ biquad, direct form I.
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Biquad {
    fn new(high_pass: bool, cutoff: f32) -> Self {
        let w = 2.0 * std::f32::consts::PI * cutoff / RATE as f32;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b = match high_pass {
            true => [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            false => [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
        };
        Self {
            b: b.map(|v| v / a0),
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// Energy in dB of each 20 ms frame of the speech band (16 kHz samples).
pub(crate) fn band_energies(samples: &[f32]) -> Vec<f32> {
    let mut high = Biquad::new(true, 300.0);
    let mut low = Biquad::new(false, 3400.0);
    let filtered: Vec<f32> = samples
        .iter()
        .map(|&s| low.process(high.process(s)))
        .collect();
    filtered
        .chunks(FRAME)
        .map(|frame| {
            let mean = frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32;
            10.0 * (mean + 1e-12).log10()
        })
        .collect()
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * p).round() as usize]
}

/// Whether each frame is silent. All false when the recording has no clear
/// quiet versus loud contrast.
fn silent_frames(samples: &[f32]) -> Vec<bool> {
    let energies = band_energies(samples);
    if energies.is_empty() {
        return Vec::new();
    }
    let mut sorted = energies.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = percentile(&sorted, 0.1);
    let speech = percentile(&sorted, 0.95);
    if speech - floor < MIN_DYNAMIC_DB {
        return vec![false; energies.len()];
    }
    let threshold = floor + THRESHOLD_FRACTION * (speech - floor);
    let mut silent: Vec<bool> = energies.iter().map(|&e| e < threshold).collect();
    // a click or breath inside a silence does not split it
    let mut i = 0;
    while i < silent.len() {
        if silent[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < silent.len() && !silent[i] {
            i += 1;
        }
        let inside = start > 0 && i < silent.len();
        if inside && i - start < MIN_SPEECH_FRAMES {
            silent[start..i].fill(true);
        }
    }
    silent
}

/// Input sample ranges to remove, in order.
fn cut_ranges(silent: &[bool], len: usize) -> Vec<(usize, usize)> {
    let max_pause = (MAX_PAUSE_SECS * RATE as f32) as usize;
    let edge = (EDGE_KEEP_SECS * RATE as f32) as usize;
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < silent.len() {
        if !silent[i] {
            i += 1;
            continue;
        }
        let start_frame = i;
        while i < silent.len() && silent[i] {
            i += 1;
        }
        let start = start_frame * FRAME;
        let end = (i * FRAME).min(len);
        let leading = start_frame == 0;
        let trailing = i == silent.len();
        let range = match (leading, trailing) {
            // all silence: nothing to anchor on, leave it
            (true, true) => None,
            (true, false) => (end - start > edge).then(|| (start, end - edge)),
            (false, true) => (end - start > edge).then(|| (start + edge, end)),
            (false, false) => {
                (end - start > max_pause).then(|| (start + max_pause / 2, end - max_pause / 2))
            }
        };
        ranges.extend(range);
    }
    ranges
}

fn apply_cuts(samples: &[f32], ranges: &[(usize, usize)]) -> (Vec<f32>, CutMap) {
    let removed: usize = ranges.iter().map(|(a, b)| b - a).sum();
    let mut out = Vec::with_capacity(samples.len() - removed);
    let mut cuts = Vec::with_capacity(ranges.len());
    let mut next = 0;
    for &(a, b) in ranges {
        out.extend_from_slice(&samples[next..a]);
        cuts.push(Cut {
            at: out.len(),
            removed: b - a,
        });
        // fade the audio after `a` into the audio after `b`
        let fade = CROSSFADE.min(b - a).min(samples.len() - b);
        for k in 0..fade {
            let w = (k as f32 + 0.5) / fade as f32;
            out.push(samples[a + k] * (1.0 - w) + samples[b + k] * w);
        }
        next = b + fade;
    }
    out.extend_from_slice(&samples[next..]);
    (out, CutMap::from_cuts(cuts))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Deterministic noise in [-amp, amp].
    pub(crate) fn noise(len: usize, amp: f32, seed: &mut u32) -> Vec<f32> {
        (0..len)
            .map(|_| {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*seed >> 8) as f32 / (1 << 24) as f32 * 2.0 * amp - amp
            })
            .collect()
    }

    /// A 1 kHz tone (speech band) over the noise.
    pub(crate) fn speech(len: usize, seed: &mut u32) -> Vec<f32> {
        let mut out = noise(len, 0.002, seed);
        for (i, s) in out.iter_mut().enumerate() {
            *s += 0.3 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / RATE as f32).sin();
        }
        out
    }

    pub(crate) fn secs(s: f32) -> usize {
        (s * RATE as f32) as usize
    }

    /// Joins (is_speech, seconds) parts.
    fn clip(parts: &[(bool, f32)]) -> Vec<f32> {
        let mut seed = 7;
        parts
            .iter()
            .flat_map(|&(is_speech, s)| match is_speech {
                true => speech(secs(s), &mut seed),
                false => noise(secs(s), 0.002, &mut seed),
            })
            .collect()
    }

    #[test]
    fn a_long_pause_becomes_one_second() {
        let input = clip(&[(true, 1.0), (false, 4.0), (true, 1.0)]);
        let (out, map) = shorten_pauses(&input);
        let len = out.len() as f32 / RATE as f32;
        assert!((len - 3.0).abs() < 0.05, "{len}");
        assert!((map.removed_samples() as f32 / RATE as f32 - 3.0).abs() < 0.05);
    }

    #[test]
    fn a_short_pause_is_left_alone() {
        let input = clip(&[(true, 1.0), (false, 0.8), (true, 1.0)]);
        let (out, map) = shorten_pauses(&input);
        assert_eq!(out, input);
        assert!(map.is_empty());
    }

    #[test]
    fn leading_and_trailing_silence_keep_half_a_second() {
        let input = clip(&[(false, 3.0), (true, 1.0), (false, 2.0)]);
        let (out, _) = shorten_pauses(&input);
        let len = out.len() as f32 / RATE as f32;
        assert!((len - 2.0).abs() < 0.05, "{len}");
    }

    #[test]
    fn speech_is_never_cut() {
        let input = clip(&[(false, 2.0), (true, 1.0), (false, 3.0), (true, 0.5)]);
        let (out, map) = shorten_pauses(&input);
        // every loud output sample comes from a loud input sample
        for (o, s) in out.iter().enumerate() {
            if s.abs() > 0.1 {
                assert!(input[map.to_input(o)].abs() > 0.05, "output {o}");
            }
        }
        let loud = |v: &[f32]| v.iter().filter(|s| s.abs() > 0.1).count();
        let lost = loud(&input) as i64 - loud(&out) as i64;
        assert!(lost.abs() < 50, "{lost}");
    }

    #[test]
    fn low_hum_counts_as_silence() {
        // a loud 50 Hz hum under the pause is outside the speech band
        let mut input = clip(&[(true, 1.0), (false, 4.0), (true, 1.0)]);
        for (i, s) in input.iter_mut().enumerate() {
            *s += 0.2 * (2.0 * std::f32::consts::PI * 50.0 * i as f32 / RATE as f32).sin();
        }
        let (out, _) = shorten_pauses(&input);
        let len = out.len() as f32 / RATE as f32;
        assert!((len - 3.0).abs() < 0.05, "{len}");
    }

    #[test]
    fn all_noise_or_all_speech_is_left_alone() {
        for parts in [[(false, 5.0)], [(true, 5.0)]] {
            let input = clip(&parts);
            let (out, map) = shorten_pauses(&input);
            assert_eq!(out.len(), input.len());
            assert!(map.is_empty());
        }
        assert_eq!(shorten_pauses(&[]).0, Vec::<f32>::new());
    }

    #[test]
    fn the_map_puts_times_back_on_the_original_timeline() {
        let input = clip(&[(true, 1.0), (false, 4.0), (true, 1.0)]);
        let (_, map) = shorten_pauses(&input);
        // the second word starts at 1.5 s after the cut, 5 s originally
        assert!((map.to_input_secs(1.6) - 4.6).abs() < 0.05);
        assert!((map.to_input_secs(0.5) - 0.5).abs() < 1e-6);
    }
}
