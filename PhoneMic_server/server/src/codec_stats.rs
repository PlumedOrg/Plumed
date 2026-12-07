//! Which audio codec phones likely use (Opus or PCM), guessed from packet
//! sizes only: the relay cannot read the audio, and the phone does not say.
//! Telling would make the rare codec a way to single users out, guessing
//! reveals nothing the relay could not already see.
//!
//! The guess, per room, from what phones sent to the desktop:
//!
//! - under [`AUDIO_MIN_BYTES`] in total: no recording, not counted;
//! - a packet over [`PCM_MIN_PACKET`]: PCM (a live PCM chunk is about 2.7 KB,
//!   4096 samples at 48 kHz brought down to 16 kHz, a file chunk 32 KB);
//! - otherwise Opus (the phone sends at most 100 ms of Opus per packet,
//!   about 400 bytes at 32 kbit/s).
//!
//! Counts are logged once a day, then reset: no room id, no IP, no time
//! finer than the day.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Below this, a room carried no recording (pairing, acks, a cancelled tap).
pub const AUDIO_MIN_BYTES: usize = 32 * 1024;
/// A packet this large is PCM.
pub const PCM_MIN_PACKET: usize = 1500;

/// What the phones of one room sent to the desktop.
#[derive(Default)]
pub struct Tally {
    bytes: AtomicUsize,
    largest_packet: AtomicUsize,
}

impl Tally {
    pub fn add(&self, envelope_len: usize, largest_packet: usize) {
        self.bytes.fetch_add(envelope_len, Ordering::Relaxed);
        self.largest_packet
            .fetch_max(largest_packet, Ordering::Relaxed);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Guess {
    NoAudio,
    Opus,
    Pcm,
}

pub fn guess(tally: &Tally) -> Guess {
    match (
        tally.bytes.load(Ordering::Relaxed),
        tally.largest_packet.load(Ordering::Relaxed),
    ) {
        (bytes, _) if bytes < AUDIO_MIN_BYTES => Guess::NoAudio,
        (_, largest) if largest >= PCM_MIN_PACKET => Guess::Pcm,
        _ => Guess::Opus,
    }
}

/// Rooms with audio since the last report, by guessed codec.
#[derive(Default)]
pub struct CodecStats {
    opus: AtomicU64,
    pcm: AtomicU64,
}

impl CodecStats {
    /// Counts a room that just closed.
    pub fn record(&self, tally: &Tally) {
        match guess(tally) {
            Guess::NoAudio => {}
            Guess::Opus => {
                self.opus.fetch_add(1, Ordering::Relaxed);
            }
            Guess::Pcm => {
                self.pcm.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// The counts since the last call, which resets them: (opus, pcm).
    pub fn take(&self) -> (u64, u64) {
        (
            self.opus.swap(0, Ordering::Relaxed),
            self.pcm.swap(0, Ordering::Relaxed),
        )
    }
}

/// The daily log line, for example
/// `audio rooms in the last 24 h: 12 (likely Opus: 11, likely PCM: 1)`.
pub fn report_line((opus, pcm): (u64, u64)) -> String {
    format!(
        "audio rooms in the last 24 h: {} (likely Opus: {opus}, likely PCM: {pcm})",
        opus + pcm
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(packets: &[usize]) -> Tally {
        let t = Tally::default();
        for &p in packets {
            t.add(p + 5, p);
        }
        t
    }

    #[test]
    fn pairing_and_acks_are_not_audio() {
        assert_eq!(guess(&tally(&[200, 60, 60])), Guess::NoAudio);
    }

    #[test]
    fn live_pcm_chunks_are_pcm() {
        // 2 s of live PCM: 4096 samples at 48 kHz, 1365 at 16 kHz, plus AES-GCM
        assert_eq!(guess(&tally(&[2730 + 41; 24])), Guess::Pcm);
    }

    #[test]
    fn small_packets_adding_up_are_opus() {
        // 100 s of Opus at 32 kbit/s, 100 ms per packet
        assert_eq!(guess(&tally(&[400 + 41; 1000])), Guess::Opus);
    }

    #[test]
    fn take_counts_then_resets() {
        let stats = CodecStats::default();
        stats.record(&tally(&[437; 1000]));
        stats.record(&tally(&[2767; 24]));
        stats.record(&tally(&[60]));
        assert_eq!(stats.take(), (1, 1));
        assert_eq!(stats.take(), (0, 0));
        assert_eq!(
            report_line((11, 1)),
            "audio rooms in the last 24 h: 12 (likely Opus: 11, likely PCM: 1)"
        );
    }

    #[test]
    fn the_thresholds_are_inclusive() {
        assert_eq!(guess(&tally(&[PCM_MIN_PACKET - 1; 100])), Guess::Opus);
        assert_eq!(guess(&tally(&[PCM_MIN_PACKET; 100])), Guess::Pcm);
        let t = Tally::default();
        t.add(AUDIO_MIN_BYTES - 1, 437);
        assert_eq!(guess(&t), Guess::NoAudio);
        t.add(1, 437);
        assert_eq!(guess(&t), Guess::Opus);
    }

    #[test]
    fn one_pcm_recording_makes_the_room_pcm() {
        // A phone that fell back to PCM (encoder failure) after Opus recordings
        let mut packets = vec![437; 1000];
        packets.push(2767);
        assert_eq!(guess(&tally(&packets)), Guess::Pcm);
    }

    #[test]
    fn the_largest_opus_message_is_not_pcm() {
        // The phone caps an Opus AUDIO at 1200 bytes (MAX_AUDIO_BYTES in
        // static/encoder.js), plus 41 bytes of epoch, IV, seq, op and tag
        assert_eq!(guess(&tally(&[1200 + 41; 100])), Guess::Opus);
    }
}
