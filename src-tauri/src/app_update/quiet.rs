//! Installing without cutting a dictation short (Plumed fork, written with
//! Claude Code). The Windows installer exits Plumed at once, and on the other
//! systems the frontend restarts it right after the install: a dictation still
//! recording, transcribing or pasting would be lost, and a paste cut in the
//! middle would leave the transcript in the clipboard instead of the user's
//! own content.
//!
//! So, once the installer is downloaded, [`wait_until_quiet`] marks the
//! install as started, which refuses every new dictation (shortcuts, Dicter,
//! SpeechMike, CLI toggle through [`refuses`]; PhoneMic, audio files and the
//! local API through [`begin_work`]) with an overlay message, then waits for
//! the running ones to end. A running meeting refuses the install instead
//! (waiting could take hours, and the update dialog covers its stop button).
//!
//! No race: the install sets its flag, then reads the recording source and
//! the meeting under their locks; a start reads the flag while holding the
//! same lock. Either the start sees the flag, or the install sees the start.

use log::{info, warn};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Answer of the install commands while a meeting is transcribed.
pub const MEETING_RUNNING: &str = "meeting-running";
/// Overlay event of a dictation refused during the install.
const REFUSED_EVENT: &str = "update-installing";
const POLL: Duration = match cfg!(test) {
    true => Duration::from_millis(5),
    false => Duration::from_millis(250),
};

static GATE: Gate = Gate::new();

struct Gate {
    installing: AtomicBool,
    /// Transcriptions not tracked by the recording source (see [`begin_work`]).
    work: AtomicUsize,
}

/// A transcription the install waits for, until dropped.
pub struct Work(&'static Gate);

impl Drop for Work {
    fn drop(&mut self) {
        self.0.work.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The install in progress: new dictations are refused until it is dropped,
/// or until Plumed restarts once [`Installing::keep`] was called.
pub struct Installing {
    gate: &'static Gate,
    keep: bool,
}

impl Installing {
    /// The update is installed: dictations stay refused until the restart.
    pub fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for Installing {
    fn drop(&mut self) {
        if !self.keep {
            self.gate.installing.store(false, Ordering::SeqCst);
        }
    }
}

impl Gate {
    const fn new() -> Self {
        Self {
            installing: AtomicBool::new(false),
            work: AtomicUsize::new(0),
        }
    }

    fn is_installing(&self) -> bool {
        self.installing.load(Ordering::SeqCst)
    }

    fn begin_work(&'static self) -> Option<Work> {
        // counted first, so an install setting its flag meanwhile waits for it
        self.work.fetch_add(1, Ordering::SeqCst);
        let work = Work(self);
        match self.is_installing() {
            true => None,
            false => Some(work),
        }
    }

    /// Sets the flag, refuses when `meeting_running`, then waits until
    /// `dictating` is false and no [`Work`] is left.
    async fn quiet(
        &'static self,
        meeting_running: impl Fn() -> bool,
        dictating: impl Fn() -> bool,
    ) -> Result<Installing, String> {
        let installing = Installing {
            gate: self,
            keep: false,
        };
        self.installing.store(true, Ordering::SeqCst);
        if meeting_running() {
            return Err(MEETING_RUNNING.to_owned());
        }
        let mut logged = false;
        while dictating() || self.work.load(Ordering::SeqCst) > 0 {
            if !logged {
                info!("Update: waiting for the current dictation to finish");
                logged = true;
            }
            tokio::time::sleep(POLL).await;
        }
        Ok(installing)
    }
}

/// Whether a dictation must not start because an update is being installed
/// (then logged and shown on the overlay). `what` names it in the log.
pub fn refuses(app: &AppHandle, what: &str) -> bool {
    if !GATE.is_installing() {
        return false;
    }
    notify_refused(app, what);
    true
}

/// Registers a transcription the recording source does not track (PhoneMic,
/// audio file, local API); `None` (logged and shown on the overlay) while an
/// update is being installed.
pub fn begin_work(app: &AppHandle, what: &str) -> Option<Work> {
    let work = GATE.begin_work();
    if work.is_none() {
        notify_refused(app, what);
    }
    work
}

fn notify_refused(app: &AppHandle, what: &str) {
    warn!("{what} refused: an update is being installed");
    crate::audio::show_recording_notification(app, REFUSED_EVENT, String::new());
}

/// Call right before installing: refuses with [`MEETING_RUNNING`] while a
/// meeting is transcribed, else refuses new dictations and waits for the
/// running ones. Keep the result alive during the install.
pub async fn wait_until_quiet(app: &AppHandle) -> Result<Installing, String> {
    let meeting = app.state::<crate::meeting::state::MeetingState>();
    GATE.quiet(
        || meeting.is_running(),
        || crate::shortcuts::shortcuts::has_cancellable_work(app),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    // Each test leaks its own gate: the global one is shared by the tests.
    fn gate() -> &'static Gate {
        Box::leak(Box::new(Gate::new()))
    }

    #[tokio::test]
    async fn work_is_refused_during_the_install_only() {
        let gate = gate();
        assert!(gate.begin_work().is_some());
        let installing = gate.quiet(|| false, || false).await.unwrap();
        assert!(gate.is_installing());
        assert!(gate.begin_work().is_none());
        // a refused start does not count as running work
        assert_eq!(gate.work.load(Ordering::SeqCst), 0);
        drop(installing);
        assert!(!gate.is_installing());
        assert!(gate.begin_work().is_some());
    }

    #[tokio::test]
    async fn a_kept_install_refuses_until_the_restart() {
        let gate = gate();
        gate.quiet(|| false, || false).await.unwrap().keep();
        assert!(gate.begin_work().is_none());
    }

    #[tokio::test]
    async fn a_running_meeting_refuses_the_install() {
        let gate = gate();
        let refused = gate.quiet(|| true, || false).await;
        assert_eq!(refused.err().as_deref(), Some(MEETING_RUNNING));
        assert!(!gate.is_installing());
        assert!(gate.begin_work().is_some());
    }

    #[tokio::test]
    async fn the_install_waits_for_running_work() {
        let gate = gate();
        let work = gate.begin_work().unwrap();
        let install = tokio::spawn(gate.quiet(|| false, || false));
        tokio::time::sleep(POLL * 10).await;
        assert!(!install.is_finished());
        drop(work);
        install.await.unwrap().unwrap().keep();
    }

    #[tokio::test]
    async fn the_install_waits_for_the_dictation() {
        let gate = gate();
        let dictating = Arc::new(AtomicBool::new(true));
        let flag = dictating.clone();
        let install = tokio::spawn(gate.quiet(|| false, move || flag.load(Ordering::SeqCst)));
        tokio::time::sleep(POLL * 10).await;
        assert!(!install.is_finished());
        dictating.store(false, Ordering::SeqCst);
        install.await.unwrap().unwrap().keep();
    }
}
