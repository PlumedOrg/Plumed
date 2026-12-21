//! Plumed fork: the automatic update checks (app releases, medical rules),
//! at startup without waiting for the model, then once a day while the app stays open, so
//! a user who never quits Plumed still gets them. Each check keeps its own
//! opt-in (update channel, medical rules toggle). Without any network they
//! wait for one, and failures make one short notice per launch. Only the
//! GUI app starts this: the headless `transcribe` and `serve` commands
//! return before (`lib.rs`). Written with Claude Code.

use log::{info, warn};
use serde::Serialize;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};

const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
/// Wall-clock polling rather than one 24 h sleep: a sleep does not count
/// the time the computer is suspended.
const TICK: Duration = Duration::from_secs(60 * 60);
/// How often a computer without network is looked at again.
const OFFLINE_TICK: Duration = Duration::from_secs(5 * 60);
const FAILED_EVENT: &str = "update-check-failed";

pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last = None;
        let mut offline_since = None;
        loop {
            let now = SystemTime::now();
            if is_due(last, now) {
                if waits_for_network(&mut offline_since, now, seems_online()) {
                    tokio::time::sleep(OFFLINE_TICK).await;
                    continue;
                }
                last = Some(now);
                run_checks(&app).await;
            }
            tokio::time::sleep(TICK).await;
        }
    });
}

/// Due at the first tick, then a day after the last run (or at once if the
/// clock went back).
fn is_due(last: Option<SystemTime>, now: SystemTime) -> bool {
    last.is_none_or(|t| now.duration_since(t).map_or(true, |d| d >= PERIOD))
}

/// An administrator's mirror may sit on a network without internet route.
fn seems_online() -> bool {
    crate::model::download::update_mirror().is_some() || crate::utils::network::has_internet_route()
}

/// Whether the due checks wait for a network (`offline_since` keeps when the
/// wait began). At most a day, in case the route test is wrong on some
/// network (a proxy reached without a default route).
fn waits_for_network(
    offline_since: &mut Option<SystemTime>,
    now: SystemTime,
    online: bool,
) -> bool {
    if online {
        *offline_since = None;
        return false;
    }
    let since = *offline_since.get_or_insert_with(|| {
        info!("No network: update checks wait for one");
        now
    });
    if is_due(Some(since), now) {
        *offline_since = None;
        return false;
    }
    true
}

/// Both checks at once (the rules check may retry for minutes while a set
/// is being published), then one notice for what failed.
async fn run_checks(app: &AppHandle) {
    let (rules, app_error) = tokio::join!(
        crate::medical::data_update::check_automatically(app),
        check_app_update(app),
    );
    tell_failure(
        app,
        CheckFailure {
            app: app_error,
            rules,
        },
    );
}

/// `app_update::check` tells the sidebar button when the user's channel has
/// a newer version. Nothing when updates are disabled. Returns why it failed.
async fn check_app_update(app: &AppHandle) -> Option<String> {
    let error = crate::app_update::check(app, false).await.err()?;
    warn!("App update check failed: {error}");
    Some(error)
}

/// Why automatic checks failed, each check's sources joined by "; ".
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CheckFailure {
    pub app: Option<String>,
    pub rules: Option<String>,
}

impl CheckFailure {
    fn is_empty(&self) -> bool {
        self.app.is_none() && self.rules.is_none()
    }
}

/// The failure the frontend shows, at most once per launch (the daily
/// checks of a computer left on would otherwise repeat it).
#[derive(Default)]
struct Notice {
    pending: Option<CheckFailure>,
    given: bool,
}

impl Notice {
    fn keep(&mut self, failure: CheckFailure) -> bool {
        if self.given || failure.is_empty() {
            return false;
        }
        self.pending = Some(failure);
        true
    }

    fn take(&mut self) -> Option<CheckFailure> {
        let failure = self.pending.take();
        self.given |= failure.is_some();
        failure
    }
}

static NOTICE: Mutex<Notice> = Mutex::new(Notice {
    pending: None,
    given: false,
});

fn notice() -> std::sync::MutexGuard<'static, Notice> {
    NOTICE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps `failure` for the frontend and tells it to come and take it.
pub fn tell_failure(app: &AppHandle, failure: CheckFailure) {
    if notice().keep(failure) {
        if let Err(e) = app.emit(FAILED_EVENT, ()) {
            warn!("Could not announce the failed update check: {e}");
        }
    }
}

/// The failure to show, handed out once.
pub fn take_failure() -> Option<CheckFailure> {
    notice().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_at_start_then_once_a_day() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(is_due(None, t0));
        assert!(!is_due(Some(t0), t0 + PERIOD - TICK));
        assert!(is_due(Some(t0), t0 + PERIOD));
    }

    #[test]
    fn without_network_the_checks_wait_at_most_a_day() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let mut since = None;
        assert!(waits_for_network(&mut since, t0, false));
        assert!(waits_for_network(&mut since, t0 + OFFLINE_TICK, false));
        assert!(!waits_for_network(&mut since, t0 + PERIOD, false));
        assert_eq!(since, None);
        assert!(waits_for_network(&mut since, t0 + PERIOD, false));
        assert!(!waits_for_network(
            &mut since,
            t0 + PERIOD + OFFLINE_TICK,
            true
        ));
        assert_eq!(since, None);
    }

    #[test]
    fn the_failure_notice_is_given_once_per_launch() {
        let failed = |app: Option<&str>, rules: Option<&str>| CheckFailure {
            app: app.map(str::to_owned),
            rules: rules.map(str::to_owned),
        };
        let mut notice = Notice::default();
        assert!(!notice.keep(failed(None, None)));
        assert_eq!(notice.take(), None);

        assert!(notice.keep(failed(Some("offline"), None)));
        // A later failure before the frontend came replaces it.
        assert!(notice.keep(failed(Some("timeout"), Some("timeout"))));
        assert_eq!(
            notice.take(),
            Some(failed(Some("timeout"), Some("timeout")))
        );
        assert_eq!(notice.take(), None);

        // Never twice in a launch.
        assert!(!notice.keep(failed(None, Some("again"))));
        assert_eq!(notice.take(), None);
    }

    #[test]
    fn due_when_the_clock_went_back() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(is_due(Some(t0), t0 - TICK));
    }
}
