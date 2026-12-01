//! Plumed fork: amnesic retention. Dictation audio and transcripts are
//! forgotten after `MAX_AGE`, and all of them when Plumed starts and closes,
//! whatever the opt-ins say (`persist_history`, `keep_recordings`): the
//! history (memory and `history.json`), the recordings folder, and the meeting
//! transcript held in memory once no recording has run for `MAX_AGE`. The
//! meeting backup is exempt (crash recovery, its own rules in
//! `meeting::backup`). The short dictation context (5 min) and the PhoneMic
//! queue (30 s) already live shorter, in memory only. Only the GUI app starts
//! this: headless `transcribe` and `serve` return before (`lib.rs`), and must
//! not touch the recordings folder a running app is using. Written with
//! Claude Code.

use crate::meeting::state::MeetingState;
use log::warn;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

pub const MAX_AGE: Duration = Duration::from_secs(60 * 60);
/// Wall-clock polling, like `daily_checks`: a sleep does not count the time
/// the computer was suspended.
const TICK: Duration = Duration::from_secs(60);

/// Set by `start`, so that `on_exit` does nothing in headless commands.
static STARTED: AtomicBool = AtomicBool::new(false);

/// Forgets what a previous run left (a crash skips `on_exit`), then expires
/// old entries every minute.
pub fn start(app: &AppHandle) {
    STARTED.store(true, Ordering::SeqCst);
    purge_all(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut meeting_idle_since = None;
        loop {
            std::thread::sleep(TICK);
            let now = SystemTime::now();
            expire(&app, now);
            let meeting = app.state::<MeetingState>();
            meeting_idle_since =
                idle_since(meeting_idle_since, meeting.holds_idle_transcript(), now);
            if is_expired(meeting_idle_since, now) {
                meeting.forget_idle_transcript(&app);
                meeting_idle_since = None;
            }
        }
    });
}

/// Called on `RunEvent::Exit`.
pub fn on_exit(app: &AppHandle) {
    if STARTED.load(Ordering::SeqCst) {
        purge_all(app);
    }
}

fn purge_all(app: &AppHandle) {
    if let Err(e) = crate::history::forget_before(app, None) {
        warn!("Retention: history not cleared: {e:#}");
    }
    if let Err(e) = crate::audio::helpers::remove_recordings_before(app, None) {
        warn!("Retention: recordings not deleted: {e:#}");
    }
}

fn expire(app: &AppHandle, now: SystemTime) {
    let Some(cutoff) = now.checked_sub(MAX_AGE) else {
        return;
    };
    let cutoff_secs = cutoff
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    if let Err(e) = crate::history::forget_before(app, Some(cutoff_secs)) {
        warn!("Retention: old history not cleared: {e:#}");
    }
    if let Err(e) = crate::audio::helpers::remove_recordings_before(app, Some(cutoff)) {
        warn!("Retention: old recordings not deleted: {e:#}");
    }
}

/// When the meeting transcript was first seen idle (`None` while recording
/// or when there is none).
fn idle_since(previous: Option<SystemTime>, idle: bool, now: SystemTime) -> Option<SystemTime> {
    match idle {
        true => previous.or(Some(now)),
        false => None,
    }
}

/// Idle for `MAX_AGE`. A clock that went back delays the expiry rather than
/// forgetting a meeting early.
fn is_expired(idle_since: Option<SystemTime>, now: SystemTime) -> bool {
    idle_since.is_some_and(|t| now.duration_since(t).is_ok_and(|d| d >= MAX_AGE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_expires_an_hour_after_it_went_idle() {
        let t0 = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let since = idle_since(None, true, t0);
        assert_eq!(since, Some(t0));
        // still idle later: the first time is kept
        let since = idle_since(since, true, t0 + TICK);
        assert_eq!(since, Some(t0));
        assert!(!is_expired(since, t0 + MAX_AGE - TICK));
        assert!(is_expired(since, t0 + MAX_AGE));
    }

    #[test]
    fn a_new_recording_restarts_the_hour() {
        let t0 = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let since = idle_since(Some(t0), false, t0 + MAX_AGE - TICK);
        assert_eq!(since, None);
        assert!(!is_expired(since, t0 + MAX_AGE));
        let since = idle_since(since, true, t0 + MAX_AGE);
        assert!(!is_expired(since, t0 + MAX_AGE + TICK));
    }

    #[test]
    fn a_clock_going_back_does_not_expire() {
        let t0 = UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(!is_expired(Some(t0), t0 - MAX_AGE));
    }
}
