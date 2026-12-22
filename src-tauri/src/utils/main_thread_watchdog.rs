//! Plumed fork: logs when the main thread, which draws every window, stops
//! answering. Commands already run elsewhere (`command_thread`), so a line
//! here points at work done on the main thread itself (window creation, a
//! `run_on_main_thread` closure, Tauri internals) and says how long the
//! interface was frozen.

use log::{debug, warn};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Runtime};

/// Time between two probes.
const INTERVAL: Duration = Duration::from_secs(1);
/// A probe answered later than this is a freeze worth logging.
const STALL: Duration = Duration::from_millis(500);
/// Longer than this, the computer was most likely asleep, not frozen.
const ASLEEP: Duration = Duration::from_secs(300);

/// Starts the watchdog thread; it ends with the event loop.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let spawned = thread::Builder::new()
        .name("main-thread-watchdog".into())
        .spawn(move || loop {
            thread::sleep(INTERVAL);
            let (answer, answered) = mpsc::channel();
            let posted = Instant::now();
            let probe = move || {
                let _ = answer.send(Instant::now());
            };
            if app.run_on_main_thread(probe).is_err() {
                return;
            }
            // Dropped unanswered when the event loop ends.
            let Ok(ran) = answered.recv() else {
                return;
            };
            match stall(ran.saturating_duration_since(posted)) {
                Stall::None => {}
                Stall::Frozen(ms) => {
                    warn!("Main thread frozen for {ms} ms (interface unresponsive)")
                }
                Stall::Asleep(ms) => {
                    debug!("Main thread probe answered after {ms} ms, computer asleep")
                }
            }
        });
    if let Err(e) = spawned {
        warn!("Could not start the main thread watchdog: {e}");
    }
}

#[derive(Debug, PartialEq)]
enum Stall {
    None,
    Frozen(u128),
    Asleep(u128),
}

fn stall(delay: Duration) -> Stall {
    if delay < STALL {
        Stall::None
    } else if delay < ASLEEP {
        Stall::Frozen(delay.as_millis())
    } else {
        Stall::Asleep(delay.as_millis())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_noticeable_delay_counts_as_a_freeze() {
        let ms = Duration::from_millis;
        assert_eq!(stall(ms(3)), Stall::None);
        assert_eq!(stall(ms(499)), Stall::None);
        assert_eq!(stall(ms(2400)), Stall::Frozen(2400));
        assert_eq!(stall(Duration::from_secs(3600)), Stall::Asleep(3_600_000));
    }
}
