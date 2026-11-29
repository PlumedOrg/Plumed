//! One phone recording being received: PCM s16le as is, or Opus packets
//! decoded on the fly into the same PCM buffer. The codec is the last byte
//! of START (`PhoneMic_server/protocol_details.md`, "Codecs audio").

use super::audio::{accumulate_pcm, accumulate_samples};
use plumed_relay_protocol::{codec, parse_start, split_opus};
use rusty_opus::OpusDecoder;

/// Longest Opus packet (120 ms) at 48 kHz, the highest Opus rate.
const MAX_PACKET_SAMPLES: usize = 48_000 * 120 / 1000;

pub struct Incoming {
    /// Mono pcm-s16 at `sample_rate`.
    pub pcm: Vec<i16>,
    pub sample_rate: u32,
    opus: Option<Opus>,
}

struct Opus {
    decoder: Box<OpusDecoder>,
    out: Vec<f32>,
}

/// Decoder output (nominally -1.0..=1.0) to a pcm-s16 sample, clamped.
fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

impl Incoming {
    /// From a START payload; `None` for a bad rate or an unknown codec
    /// (the recording is then ignored up to the next START).
    pub fn start(payload: &[u8]) -> Option<Self> {
        let (sample_rate, codec) = parse_start(payload)?;
        let opus = match codec {
            codec::PCM => None,
            codec::OPUS => Some(Opus {
                // Refuses rates Opus does not decode natively
                decoder: Box::new(OpusDecoder::new(i32::try_from(sample_rate).ok()?, 1).ok()?),
                out: vec![0.0; MAX_PACKET_SAMPLES],
            }),
            _ => return None,
        };
        Some(Self {
            pcm: Vec::new(),
            sample_rate,
            opus,
        })
    }

    /// One AUDIO payload. A full buffer stops growing (the recording is cut
    /// at its cap); a malformed Opus payload or packet is skipped.
    pub fn push(&mut self, payload: &[u8]) {
        let Some(opus) = self.opus.as_mut() else {
            accumulate_pcm(&mut self.pcm, payload);
            return;
        };
        let Some(packets) = split_opus(payload) else {
            log::debug!("PhoneMic: malformed Opus payload skipped");
            return;
        };
        for packet in packets {
            // An empty packet would ask the decoder to conceal a loss
            if packet.is_empty() {
                continue;
            }
            match opus.decoder.decode(packet, opus.out.len(), &mut opus.out) {
                Ok(n) => {
                    let samples = opus.out[..n].iter().map(|&s| to_i16(s));
                    if !accumulate_samples(&mut self.pcm, samples) {
                        return;
                    }
                }
                Err(e) => log::debug!("PhoneMic: Opus packet skipped: {e}"),
            }
        }
    }
}

/// Test audio for this module and `protocol`.
#[cfg(test)]
pub(crate) mod test_audio {
    use rusty_opus::{Application, OpusEncoder};

    /// START payload with a codec byte.
    pub(crate) fn start(rate: u32, codec: u8) -> Vec<u8> {
        let mut payload = rate.to_be_bytes().to_vec();
        payload.push(codec);
        payload
    }

    /// 1 s of a 440 Hz tone at `rate`, as `len(u16 BE) || packet` AUDIO payloads of 5 packets.
    pub(crate) fn opus_tone(rate: u32) -> (Vec<f32>, Vec<Vec<u8>>) {
        let frame = rate as usize / 50;
        let tone: Vec<f32> = (0..rate as usize)
            .map(|i| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin())
            .collect();
        let mut encoder = OpusEncoder::new(rate as i32, 1, Application::Voip).unwrap();
        let mut out = [0u8; 1500];
        let packets: Vec<Vec<u8>> = tone
            .chunks_exact(frame)
            .map(|f| {
                let n = encoder.encode(f, frame, &mut out).unwrap();
                out[..n].to_vec()
            })
            .collect();
        let payloads = packets
            .chunks(5)
            .map(|group| {
                group
                    .iter()
                    .flat_map(|p| {
                        (p.len() as u16)
                            .to_be_bytes()
                            .into_iter()
                            .chain(p.iter().copied())
                    })
                    .collect()
            })
            .collect();
        (tone, payloads)
    }
}

#[cfg(test)]
mod tests {
    use super::test_audio::{opus_tone, start};
    use super::*;
    use crate::remote_mic::audio::MAX_SAMPLES;

    #[test]
    fn a_start_without_codec_byte_is_pcm() {
        let mut rec = Incoming::start(&16000u32.to_be_bytes()).unwrap();
        rec.push(&[0x00, 0x00, 0xff, 0x7f]);
        assert_eq!(rec.pcm, vec![0, i16::MAX]);
        let mut rec = Incoming::start(&start(16000, codec::PCM)).unwrap();
        rec.push(&[0x01, 0x00]);
        assert_eq!(rec.pcm, vec![1]);
    }

    #[test]
    fn unknown_codecs_and_rates_opus_cannot_decode_are_refused() {
        assert!(Incoming::start(&start(16000, 2)).is_none());
        assert!(Incoming::start(&start(44100, codec::OPUS)).is_none());
        assert!(Incoming::start(&start(44100, codec::PCM)).is_some());
    }

    #[test]
    fn opus_is_decoded_into_the_pcm_buffer() {
        for rate in [8000, 12000, 16000, 24000, 48000] {
            let (tone, payloads) = opus_tone(rate);
            let mut rec = Incoming::start(&start(rate, codec::OPUS)).unwrap();
            for payload in &payloads {
                rec.push(payload);
            }
            assert_eq!(rec.pcm.len(), tone.len(), "{rate} Hz");
            // Same tone back, give or take the codec delay: compare energies
            // past the first 100 ms
            let skip = rate as usize / 10;
            let energy = |v: &mut dyn Iterator<Item = f32>| v.map(|s| s * s).sum::<f32>();
            let sent = energy(&mut tone[skip..].iter().copied());
            let got = energy(&mut rec.pcm[skip..].iter().map(|&s| s as f32 / i16::MAX as f32));
            assert!(
                (got / sent - 1.0).abs() < 0.2,
                "{rate} Hz: energy ratio {}",
                got / sent
            );
            // and the same pitch: 440 Hz crosses zero 880 times a second
            let crossings = rec.pcm[skip..]
                .windows(2)
                .filter(|w| (w[0] < 0) != (w[1] < 0))
                .count() as f32;
            let expected = 880.0 * 0.9;
            assert!(
                (crossings / expected - 1.0).abs() < 0.02,
                "{rate} Hz: {crossings} zero crossings"
            );
        }
    }

    #[test]
    fn malformed_opus_is_skipped_without_ending_the_recording() {
        let (_, payloads) = opus_tone(16000);
        let mut rec = Incoming::start(&start(16000, codec::OPUS)).unwrap();
        // Length past the end, then a packet the decoder refuses
        rec.push(&[0x00, 0x09, 0xaa]);
        rec.push(&[0x00, 0x00, 0x00, 0x01, 0xff]);
        assert!(rec.pcm.is_empty());
        rec.push(&payloads[0]);
        assert_eq!(rec.pcm.len(), 5 * 320);
    }

    #[test]
    fn pcm_drops_a_trailing_odd_byte() {
        let mut rec = Incoming::start(&start(16000, codec::PCM)).unwrap();
        rec.push(&[0x01, 0x00, 0x02]);
        assert_eq!(rec.pcm, vec![1]);
    }

    #[test]
    fn empty_opus_packets_are_skipped() {
        let (_, payloads) = opus_tone(16000);
        let mut rec = Incoming::start(&start(16000, codec::OPUS)).unwrap();
        rec.push(&[0x00, 0x00]);
        rec.push(&[]);
        assert!(rec.pcm.is_empty());
        let mut with_empty = vec![0x00, 0x00];
        with_empty.extend_from_slice(&payloads[0]);
        rec.push(&with_empty);
        assert_eq!(rec.pcm.len(), 5 * 320);
    }

    #[test]
    fn both_codecs_stop_growing_at_the_sample_cap() {
        let mut pcm = Incoming::start(&start(16000, codec::PCM)).unwrap();
        pcm.pcm = vec![0; MAX_SAMPLES - 1];
        // Two samples would pass the cap: the whole payload is dropped
        pcm.push(&[1, 0, 2, 0]);
        assert_eq!(pcm.pcm.len(), MAX_SAMPLES - 1);
        pcm.push(&[1, 0]);
        assert_eq!(pcm.pcm.len(), MAX_SAMPLES);

        let (_, payloads) = opus_tone(16000);
        let mut opus = Incoming::start(&start(16000, codec::OPUS)).unwrap();
        // Room for one 20 ms packet (320 samples) and a bit
        opus.pcm = vec![0; MAX_SAMPLES - 400];
        opus.push(&payloads[0]);
        assert_eq!(opus.pcm.len(), MAX_SAMPLES - 80);
        opus.push(&payloads[1]);
        assert_eq!(opus.pcm.len(), MAX_SAMPLES - 80);
    }

    #[test]
    fn random_payloads_neither_panic_nor_break_the_decoder() {
        // Deterministic xorshift, no dependency
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let (_, payloads) = opus_tone(48000);
        let mut rec = Incoming::start(&start(48000, codec::OPUS)).unwrap();
        for i in 0..2000 {
            let len = (next() % 1300) as usize;
            let mut payload: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            // Half of them well framed, so the decoder sees garbage packets
            if i % 2 == 0 && len >= 2 {
                let inner = (len - 2) as u16;
                payload[..2].copy_from_slice(&inner.to_be_bytes());
            }
            rec.push(&payload);
        }
        // At most one 120 ms packet per 3 bytes of payload
        assert!(rec.pcm.len() <= 2000 * 1300 / 3 * MAX_PACKET_SAMPLES);
        let before = rec.pcm.len();
        rec.push(&payloads[0]);
        assert_eq!(rec.pcm.len() - before, 5 * 960);
    }

    #[test]
    fn decoded_samples_are_clamped() {
        assert_eq!(to_i16(0.0), 0);
        assert_eq!(to_i16(1.0), i16::MAX);
        assert_eq!(to_i16(3.0), i16::MAX);
        assert_eq!(to_i16(-3.0), -i16::MAX);
        assert_eq!(to_i16(f32::NAN), 0);
    }
}
