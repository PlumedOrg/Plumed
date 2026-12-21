//! Plumed fork (written with Claude Code): a microphone stream that reopens
//! itself when the system invalidates it during a recording. On Windows,
//! plugging in a Bluetooth headset switches it from its music profile (A2DP)
//! to its call profile (HFP) right as Plumed opens its microphone: WASAPI then
//! reports the device as no longer available and the stream sends nothing
//! more, so the first dictation came back empty (upstream Kieirra/murmure#408).
//! A stream error now reopens the microphone a few times, feeding the same
//! writer thread (same WAV file, chunker and preview), and the recording is
//! marked lost when every attempt failed.

use anyhow::Result;
use log::{info, warn};
use parking_lot::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// Reopen attempts per recording.
pub const MAX_REOPENS: u32 = 3;

/// A started or startable input stream.
pub trait Input: Send + 'static {
    fn play(&self) -> Result<()>;
}

/// Handed to each stream's error callback: reports that this stream failed.
#[derive(Clone)]
pub struct FailureSignal {
    generation: u32,
    tx: Sender<u32>,
}

impl FailureSignal {
    pub fn report(&self) {
        let _ = self.tx.send(self.generation);
    }
}

/// Opens a stream sending its audio to the given sender and its errors to
/// the signal. Called once per reopen attempt.
pub type Opener<S> = Box<dyn FnMut(Sender<Vec<f32>>, FailureSignal) -> Result<S> + Send>;

struct Shared<S> {
    stream: Option<S>,
    /// Both `None` once closed, so that dropping the stream disconnects the
    /// writer thread and the reviver.
    samples: Option<Sender<Vec<f32>>>,
    failures: Option<Sender<u32>>,
    /// Increased at each reopen: failures of replaced streams are ignored.
    generation: u32,
    playing: bool,
    lost: bool,
}

pub struct RevivableInput<S: Input> {
    shared: Arc<Mutex<Shared<S>>>,
}

impl<S: Input> RevivableInput<S> {
    /// Opens the first stream with `first` and starts the thread reopening it
    /// with `opener` on failure, `delay` after each failure so the device
    /// finishes switching.
    pub fn open(
        samples: Sender<Vec<f32>>,
        first: impl FnOnce(Sender<Vec<f32>>, FailureSignal) -> Result<S>,
        opener: Opener<S>,
        delay: Duration,
    ) -> Result<Self> {
        let (failures, failed) = mpsc::channel();
        let stream = first(
            samples.clone(),
            FailureSignal {
                generation: 0,
                tx: failures.clone(),
            },
        )?;
        let shared = Arc::new(Mutex::new(Shared {
            stream: Some(stream),
            samples: Some(samples),
            failures: Some(failures),
            generation: 0,
            playing: false,
            lost: false,
        }));
        let reviver = shared.clone();
        std::thread::spawn(move || revive(&reviver, &failed, opener, delay));
        Ok(Self { shared })
    }

    /// Starts the stream, and every stream reopened later.
    pub fn play(&self) -> Result<()> {
        let mut shared = self.shared.lock();
        shared.playing = true;
        match &shared.stream {
            Some(stream) => stream.play(),
            None => Ok(()),
        }
    }

    /// Stops the stream for good. Idempotent.
    pub fn close(&self) {
        let stream = {
            let mut shared = self.shared.lock();
            shared.samples = None;
            shared.failures = None;
            shared.playing = false;
            shared.stream.take()
        };
        drop(stream);
    }

    /// Whether the stream failed and could not be reopened.
    pub fn lost(&self) -> bool {
        self.shared.lock().lost
    }
}

impl<S: Input> Drop for RevivableInput<S> {
    fn drop(&mut self) {
        self.close();
    }
}

fn revive<S: Input>(
    shared: &Mutex<Shared<S>>,
    failed: &Receiver<u32>,
    mut opener: Opener<S>,
    delay: Duration,
) {
    let mut attempts = 0;
    while let Ok(generation) = failed.recv() {
        if generation != shared.lock().generation {
            continue;
        }
        loop {
            if attempts == MAX_REOPENS {
                warn!("Microphone lost: {MAX_REOPENS} reopen attempts failed");
                let stream = {
                    let mut shared = shared.lock();
                    shared.lost = true;
                    shared.stream.take()
                };
                drop(stream);
                return;
            }
            attempts += 1;
            std::thread::sleep(delay);
            match reopen(shared, &mut opener) {
                Ok(Reopen::Done) => {
                    info!("Microphone reopened after a stream error (attempt {attempts})");
                    break;
                }
                Ok(Reopen::Closed) => return,
                Err(e) => warn!("Microphone reopen attempt {attempts} failed: {e:#}"),
            }
        }
    }
}

enum Reopen {
    Done,
    Closed,
}

fn reopen<S: Input>(shared: &Mutex<Shared<S>>, opener: &mut Opener<S>) -> Result<Reopen> {
    let (old, samples, signal) = {
        let mut shared = shared.lock();
        let (Some(samples), Some(failures)) = (shared.samples.clone(), shared.failures.clone())
        else {
            return Ok(Reopen::Closed);
        };
        shared.generation += 1;
        let signal = FailureSignal {
            generation: shared.generation,
            tx: failures,
        };
        (shared.stream.take(), samples, signal)
    };
    // release the device before opening it again
    drop(old);
    let stream = opener(samples, signal)?;
    let mut guard = shared.lock();
    if guard.samples.is_none() {
        drop(guard);
        drop(stream);
        return Ok(Reopen::Closed);
    }
    if guard.playing {
        stream.play()?;
    }
    guard.stream = Some(stream);
    Ok(Reopen::Done)
}

/// What reached the writer thread during a recording.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Received {
    pub samples: usize,
    /// Whether any sample was not exactly zero.
    pub signal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputCheck {
    Fine,
    /// Only exact zeros for at least `DIGITAL_SILENCE_MIN_SECS`: a muted or
    /// blocked microphone.
    DigitalSilence,
    /// The microphone stopped sending audio (or never started): lost, or under
    /// a quarter of the recording's length received.
    Failed,
}

const DIGITAL_SILENCE_MIN_SECS: usize = 2;
/// Recordings shorter than this are never judged failed: the first buffer may
/// take a few hundred milliseconds to arrive.
const FAILED_MIN_SECS: f64 = 1.0;

pub fn input_check(
    received: Received,
    sample_rate: u32,
    recorded: Duration,
    lost: bool,
) -> InputCheck {
    let received_secs = received.samples as f64 / f64::from(sample_rate.max(1));
    let recorded_secs = recorded.as_secs_f64();
    if lost || (recorded_secs >= FAILED_MIN_SECS && received_secs < recorded_secs / 4.0) {
        InputCheck::Failed
    } else if !received.signal
        && received.samples >= sample_rate as usize * DIGITAL_SILENCE_MIN_SECS
    {
        InputCheck::DigitalSilence
    } else {
        InputCheck::Fine
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    /// Streams opened so far (their failure signal) and how many played.
    #[derive(Default)]
    struct Log {
        opened: Mutex<Vec<FailureSignal>>,
        played: AtomicUsize,
    }

    struct Fake {
        log: Arc<Log>,
        _samples: Sender<Vec<f32>>,
    }

    impl Input for Fake {
        fn play(&self) -> Result<()> {
            self.log.played.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    /// Opens fake streams; the opens listed in `failing` (0 = the first) fail.
    fn opener(log: &Arc<Log>, opens: &Arc<AtomicUsize>, failing: &'static [usize]) -> Opener<Fake> {
        let (log, opens) = (log.clone(), opens.clone());
        Box::new(move |samples, signal| {
            if failing.contains(&opens.fetch_add(1, Ordering::SeqCst)) {
                anyhow::bail!("device busy");
            }
            log.opened.lock().push(signal);
            Ok(Fake {
                log: log.clone(),
                _samples: samples,
            })
        })
    }

    fn input(failing: &'static [usize]) -> (RevivableInput<Fake>, Arc<Log>, Receiver<Vec<f32>>) {
        let log = Arc::new(Log::default());
        let opens = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel();
        let input = RevivableInput::open(
            tx,
            opener(&log, &opens, failing),
            opener(&log, &opens, failing),
            Duration::ZERO,
        )
        .unwrap();
        (input, log, rx)
    }

    fn wait_until(condition: impl Fn() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < Duration::from_secs(5), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn fail_stream(log: &Log, index: usize) {
        log.opened.lock()[index].report();
    }

    #[test]
    fn a_failed_stream_is_reopened_and_started_again() {
        let (input, log, _rx) = input(&[]);
        input.play().unwrap();
        fail_stream(&log, 0);
        wait_until(|| log.played.load(Ordering::SeqCst) == 2);
        assert_eq!(log.opened.lock().len(), 2);
        assert!(!input.lost());
    }

    #[test]
    fn a_stream_reopened_before_the_recording_starts_waits_for_it() {
        let (input, log, _rx) = input(&[]);
        fail_stream(&log, 0);
        wait_until(|| log.opened.lock().len() == 2);
        assert_eq!(log.played.load(Ordering::SeqCst), 0);
        input.play().unwrap();
        assert_eq!(log.played.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_late_failure_of_a_replaced_stream_is_ignored() {
        let (_input, log, _rx) = input(&[]);
        fail_stream(&log, 0);
        wait_until(|| log.opened.lock().len() == 2);
        fail_stream(&log, 0);
        // the next real failure still reopens, so the stale one was handled first
        fail_stream(&log, 1);
        wait_until(|| log.opened.lock().len() == 3);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(log.opened.lock().len(), 3);
    }

    #[test]
    fn failed_reopen_attempts_are_retried() {
        let (input, log, _rx) = input(&[1, 2]);
        fail_stream(&log, 0);
        wait_until(|| log.opened.lock().len() == 2);
        assert!(!input.lost());
    }

    #[test]
    fn the_microphone_is_lost_once_every_attempt_failed() {
        let (input, log, _rx) = input(&[1, 2, 3]);
        fail_stream(&log, 0);
        wait_until(|| input.lost());
        assert_eq!(log.opened.lock().len(), 1);
    }

    #[test]
    fn attempts_are_counted_over_the_whole_recording() {
        let (input, log, _rx) = input(&[]);
        for index in 0..MAX_REOPENS as usize {
            fail_stream(&log, index);
            wait_until(|| log.opened.lock().len() == index + 2);
        }
        fail_stream(&log, MAX_REOPENS as usize);
        wait_until(|| input.lost());
    }

    #[test]
    fn closing_disconnects_the_writer() {
        let (input, _log, rx) = input(&[]);
        input.close();
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn dropping_disconnects_the_writer() {
        let (input, log, rx) = input(&[]);
        fail_stream(&log, 0);
        wait_until(|| log.opened.lock().len() == 2);
        drop(input);
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    const RATE: u32 = 16_000;

    fn received(secs: f64, signal: bool) -> Received {
        Received {
            samples: (secs * f64::from(RATE)) as usize,
            signal,
        }
    }

    fn check(received: Received, recorded_secs: f64, lost: bool) -> InputCheck {
        input_check(received, RATE, Duration::from_secs_f64(recorded_secs), lost)
    }

    #[test]
    fn a_recording_with_sound_is_fine() {
        assert_eq!(check(received(3.0, true), 3.1, false), InputCheck::Fine);
    }

    #[test]
    fn only_zeros_is_digital_silence() {
        assert_eq!(
            check(received(3.0, false), 3.1, false),
            InputCheck::DigitalSilence
        );
        // too short to judge
        assert_eq!(check(received(1.5, false), 1.6, false), InputCheck::Fine);
    }

    #[test]
    fn a_microphone_sending_nothing_failed() {
        assert_eq!(check(received(0.0, false), 3.0, false), InputCheck::Failed);
        assert_eq!(check(received(0.5, true), 3.0, false), InputCheck::Failed);
    }

    #[test]
    fn a_short_recording_whose_first_buffer_is_late_is_not_failed() {
        assert_eq!(check(received(0.0, false), 0.8, false), InputCheck::Fine);
        assert_eq!(check(received(0.4, true), 1.2, false), InputCheck::Fine);
    }

    #[test]
    fn a_lost_microphone_failed_whatever_it_sent() {
        assert_eq!(check(received(3.0, true), 3.1, true), InputCheck::Failed);
    }
}
