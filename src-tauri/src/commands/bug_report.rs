//! Debug information for the bug report dialog (Plumed fork, see
//! `bug_report`). Written with Claude Code.

use crate::bug_report::{self, BugReport};
use tauri::{command, AppHandle};

/// The debug information as TOML, after testing the connections (about 10 s
/// at worst).
#[command]
pub async fn get_bug_report(app: AppHandle) -> BugReport {
    bug_report::report(&app).await
}
