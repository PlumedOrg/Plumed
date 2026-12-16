//! Checks for, and on the user's explicit request downloads, newer signed
//! data sets: the medical data (`medical-data` release) and the dictation
//! rules (`dictation-rules` release), see `medical-data/SOURCE.md` (Plumed
//! fork). One check, one offer and one setting cover both. The automatic
//! check (at startup, then daily) only runs once the user agreed to it, and
//! fetches only the small signed manifests, with no identifier and no
//! cookie; nothing else is downloaded without a click. A set can also be
//! installed from files downloaded by hand, with the same checks. Files
//! come from GitHub, else from the Plumed relays (see [`sources`]). Written
//! with Claude Code.

use super::data_set::{
    self,
    diff::FileDiff,
    manifest::{Manifest, ManifestFile},
    ActiveData, DictationData, Kind, SetError, Spec, StagedFile,
};
use crate::admin::admin::report;
use crate::model::download::{relay_bases, update_mirror};
use crate::settings::AppSettings;
use log::{info, warn};
use plumed_relay_protocol::releases::{ReleaseFile, GITHUB_URL};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// Per file: the dictionary rules are about 10 MB, institutional networks slow.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
/// GitHub sends release assets through a redirect to its storage host.
const MAX_REDIRECTS: usize = 5;
/// No version, no system: nothing tells users apart.
const USER_AGENT: &str = "Plumed";

const OFFER_EVENT: &str = "medical-data-update-available";
const PROGRESS_EVENT: &str = "medical-data-download-progress";
const CHECK_FAILED_EVENT: &str = "medical-data-check-failed";

/// The kinds of downloadable sets, see [`data_set::Kind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
    Medical,
    Dictation,
}

/// Runs `$body` with `$K` the [`data_set::Kind`] type of `$kind`.
macro_rules! with_kind {
    ($kind:expr, $K:ident => $body:expr) => {
        match $kind {
            SetKind::Medical => {
                type $K = ActiveData;
                $body
            }
            SetKind::Dictation => {
                type $K = DictationData;
                $body
            }
        }
    };
}

impl SetKind {
    /// In the order they are checked and shown.
    const ALL: [SetKind; 2] = [SetKind::Medical, SetKind::Dictation];

    fn spec(self) -> &'static Spec {
        with_kind!(self, K => K::SPEC)
    }

    /// The release carrying the set (`medical-data`), which must never be the
    /// "latest" one (the app updater reads `releases/latest/download/latest.json`).
    fn release(self) -> &'static str {
        self.spec().name
    }

    fn active_version(self) -> String {
        with_kind!(self, K => data_set::active::<K>().version().to_string())
    }

    fn downloaded_version(self) -> Option<String> {
        with_kind!(self, K => data_set::active::<K>().downloaded().map(str::to_string))
    }

    fn skipped(self, settings: &mut AppSettings) -> &mut String {
        match self {
            SetKind::Medical => &mut settings.medical_data_skipped_version,
            SetKind::Dictation => &mut settings.dictation_rules_skipped_version,
        }
    }
}

/// A set the frontend refers to: the parts of an offer it answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetVersion {
    pub kind: SetKind,
    pub version: String,
}

/// One newer set in the update dialog.
#[derive(Debug, Clone, Serialize)]
pub struct OfferPart {
    pub kind: SetKind,
    pub version: String,
    pub notes: String,
    pub file_count: usize,
    pub total_size: u64,
}

/// What the update dialog shows: every newer set, in [`SetKind::ALL`] order.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateOffer {
    pub parts: Vec<OfferPart>,
}

/// The data now in use after a download, a manual install or a reset.
#[derive(Debug, Clone, Serialize)]
pub struct DataChange {
    pub version: String,
    pub dictation_version: String,
    /// Saved edits whose rule the new data no longer has (still saved).
    pub orphaned_edits: usize,
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: u64,
}

/// A verified manifest newer than the set of its kind in use.
struct Pending {
    kind: SetKind,
    manifest: Manifest,
    bytes: Vec<u8>,
    signature: String,
    /// Found by the automatic check and not answered yet.
    prompt: bool,
    /// Folder the files were already downloaded into for the review of
    /// the changes, reused by the install.
    staged: Option<PathBuf>,
}

impl Pending {
    fn is(&self, set: &SetVersion) -> bool {
        self.kind == set.kind && self.manifest.version == set.version
    }

    fn part(&self) -> OfferPart {
        OfferPart {
            kind: self.kind,
            version: self.manifest.version.clone(),
            notes: self.manifest.notes.clone(),
            file_count: self.manifest.files.len(),
            total_size: self.manifest.total_size(),
        }
    }

    fn set_version(&self) -> SetVersion {
        SetVersion {
            kind: self.kind,
            version: self.manifest.version.clone(),
        }
    }
}

/// What the last check found.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CheckOutcome {
    UpToDate,
    UpdateFound { found: Vec<SetVersion> },
    Failed { error: String },
}

/// The last check of this launch, shown in the settings (kept in memory
/// only).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CheckReport {
    /// Unix time in milliseconds.
    pub checked_at: u64,
    #[serde(flatten)]
    pub outcome: CheckOutcome,
}

/// The checks of this launch, and the failure notice the frontend shows at
/// most once per launch when an automatic check failed.
#[derive(Default)]
struct CheckHistory {
    last: Option<CheckReport>,
    failure_notice: Option<String>,
    notice_given: bool,
}

impl CheckHistory {
    fn record(&mut self, report: CheckReport, at_startup: bool) {
        if let (true, false, CheckOutcome::Failed { error }) =
            (at_startup, self.notice_given, &report.outcome)
        {
            self.failure_notice = Some(error.clone());
        }
        self.last = Some(report);
    }

    /// The startup failure to tell the user about, once.
    fn take_failure_notice(&mut self) -> Option<String> {
        let notice = self.failure_notice.take();
        self.notice_given |= notice.is_some();
        notice
    }
}

static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());
static HISTORY: Mutex<CheckHistory> = Mutex::new(CheckHistory {
    last: None,
    failure_notice: None,
    notice_given: false,
});
static CHECKING: AtomicBool = AtomicBool::new(false);
static INSTALLING: AtomicBool = AtomicBool::new(false);

fn pending() -> std::sync::MutexGuard<'static, Vec<Pending>> {
    PENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn history() -> std::sync::MutexGuard<'static, CheckHistory> {
    HISTORY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The offer of the `pending` sets `shown` keeps, `None` when it keeps none.
fn offer_of<'a>(
    pending: impl IntoIterator<Item = &'a Pending>,
    shown: impl Fn(&Pending) -> bool,
) -> Option<UpdateOffer> {
    let parts: Vec<OfferPart> = pending
        .into_iter()
        .filter(|p| shown(p))
        .map(Pending::part)
        .collect();
    (!parts.is_empty()).then_some(UpdateOffer { parts })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

/// What a check of every kind found: the newer sets, and why the check of
/// the other kinds failed.
struct CheckResult {
    found: Vec<Pending>,
    errors: Vec<String>,
}

impl CheckResult {
    /// A failure only when nothing was found: a newer set is still offered
    /// when the check of the other kind failed (logged).
    fn report(&self) -> CheckReport {
        let outcome = match (self.found.is_empty(), self.errors.is_empty()) {
            (false, _) => CheckOutcome::UpdateFound {
                found: self.found.iter().map(Pending::set_version).collect(),
            },
            (true, true) => CheckOutcome::UpToDate,
            (true, false) => CheckOutcome::Failed {
                error: self.errors.join("; "),
            },
        };
        CheckReport {
            checked_at: now_ms(),
            outcome,
        }
    }
}

/// A place the release files are downloaded from.
#[derive(Debug, Clone)]
struct Source {
    base: String,
    /// github.com, whose paths start with the repository; the relays' do not.
    github: bool,
}

impl Source {
    fn github() -> Self {
        Source {
            base: GITHUB_URL.to_owned(),
            github: true,
        }
    }

    fn relay(base: &str) -> Self {
        Source {
            base: base.to_owned(),
            github: false,
        }
    }

    fn url(&self, release: &str, file: &str) -> String {
        let file = ReleaseFile::Asset {
            tag: release.to_owned(),
            asset: file.to_owned(),
        };
        let path = match self.github {
            true => file.github_path(),
            false => file.path(),
        };
        format!("{}{path}", self.base.trim_end_matches('/'))
    }
}

/// GitHub, then each Plumed relay in order (they stream the same release
/// files from GitHub, for networks blocking github.com). Safe: every file is
/// checked against the signed manifest, so a relay can at worst hide an update.
/// With an administrator update mirror, only the mirror (`relay_bases`).
fn sources() -> Vec<Source> {
    let relays = relay_bases().into_iter().map(Source::relay);
    let github = update_mirror().is_none().then(Source::github);
    github.into_iter().chain(relays).collect()
}

/// Direct GitHub links (the administrator update mirror's when there is one)
/// to every file of the `kind` release (data files, then the manifest and its
/// signature), to download them with a browser for an offline update. The
/// publishing script uploads every allowed file gzip-compressed (`<name>.gz`,
/// see `ManifestFile::gzip`).
pub fn download_links(kind: SetKind) -> Vec<String> {
    let spec = kind.spec();
    let github = update_mirror().map_or_else(Source::github, Source::relay);
    spec.allowed
        .iter()
        .map(|file| data_set::manifest::gzip_asset_name(file))
        .chain([spec.manifest_file, spec.signature_file].map(str::to_string))
        .map(|file| github.url(spec.name, &file))
        .collect()
}

/// The failures of the sources tried so far, logged as they come.
#[derive(Default)]
struct Failures(Vec<String>);

impl Failures {
    fn push(&mut self, source: &Source, error: String) {
        warn!("{} failed: {error}", source.base);
        self.0.push(format!("{}: {error}", source.base));
    }

    fn into_error(self) -> String {
        self.0.join("; ")
    }
}

/// Streams `url` to `on_chunk`, refusing more than `max` bytes. Returns the
/// byte count.
async fn fetch(
    client: &crate::utils::http::Client,
    url: &str,
    max: u64,
    mut on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u64, String> {
    let mut response = client.get(url, &[]).await?;
    if !response.is_success() {
        return Err(format!("HTTP {} for {url}", response.status()));
    }
    if response.content_length().is_some_and(|len| len > max) {
        return Err(format!("{url} is larger than announced"));
    }
    let mut received = 0u64;
    while let Some(chunk) = response.chunk().await? {
        received += chunk.len() as u64;
        if received > max {
            return Err(format!("{url} is larger than announced"));
        }
        on_chunk(&chunk)?;
    }
    Ok(received)
}

async fn fetch_small(
    client: &crate::utils::http::Client,
    url: &str,
    max: u64,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fetch(client, url, max, |chunk| {
        bytes.extend_from_slice(chunk);
        Ok(())
    })
    .await?;
    Ok(bytes)
}

/// The online manifest of `kind` if it is valid and newer than the set in use.
async fn fetch_newer(kind: SetKind) -> Result<Option<Pending>, SetError> {
    let key = data_set::public_key().ok_or("Data updates are not available")?;
    let app_version = data_set::app_version().ok_or("No app data folder")?;
    let (bytes, signature) = first_manifest(&sources(), kind.spec(), kind.release()).await?;
    let active = tauri::async_runtime::spawn_blocking(move || kind.active_version())
        .await
        .map_err(|e| e.to_string())?;
    let checked =
        data_set::checked_manifest(kind.spec(), key, &bytes, &signature, app_version, &active);
    let Some((manifest, newer)) = unless_app_too_old(kind, checked)? else {
        return Ok(None);
    };
    Ok(newer.then_some(Pending {
        kind,
        manifest,
        bytes,
        signature,
        prompt: false,
        staged: None,
    }))
}

/// A set made for a newer Plumed is no update, not a failure: the app update
/// brings it, so the check stays quiet instead of showing an error at every
/// launch until the user updates (example: a set needing 1.13.0 seen by
/// 1.12.0 gives `Ok(None)`).
fn unless_app_too_old<T>(
    kind: SetKind,
    checked: Result<T, SetError>,
) -> Result<Option<T>, SetError> {
    match checked {
        Ok(found) => Ok(Some(found)),
        Err(SetError::AppTooOld { min_app_version }) => {
            info!(
                "The published {} need Plumed {min_app_version} or newer, waiting for the app update",
                kind.spec().name
            );
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// The manifest of a set and its signature, both from the first of `sources`
/// that serves them (never mixed: they must match).
async fn first_manifest(
    sources: &[Source],
    spec: &Spec,
    release: &str,
) -> Result<(Vec<u8>, String), String> {
    let mut failures = Failures::default();
    for source in sources {
        match fetch_manifest(spec, release, source).await {
            Ok(found) => return Ok(found),
            Err(e) => failures.push(source, e),
        }
    }
    Err(failures.into_error())
}

/// The manifest of a set and its signature, both from `source`.
async fn fetch_manifest(
    spec: &Spec,
    release: &str,
    source: &Source,
) -> Result<(Vec<u8>, String), String> {
    let url = source.url(release, spec.manifest_file);
    let client = crate::utils::http::client(&url, CHECK_TIMEOUT, USER_AGENT, MAX_REDIRECTS)?;
    let bytes = fetch_small(&client, &url, data_set::manifest::MAX_MANIFEST_SIZE).await?;
    let signature = fetch_small(
        &client,
        &source.url(release, spec.signature_file),
        data_set::manifest::MAX_SIGNATURE_SIZE,
    )
    .await?;
    let signature = String::from_utf8(signature).map_err(|e| e.to_string())?;
    Ok((bytes, signature))
}

/// How long to wait before each new check when the signature does not match
/// the manifest: GitHub serves each asset through its own cache, so for a
/// few minutes after a publish it can hand out the new signature with the
/// old manifest (or the other way round). The automatic check, in the
/// background, keeps trying for about 4 minutes.
const AUTOMATIC_RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
];
/// "Check now" retries once, then hands over to a background check.
const MANUAL_RETRY_DELAYS: [Duration; 1] = [Duration::from_secs(10)];

/// Ends the error when the signature still does not match after the retry.
pub const PUBLISHING_HINT: &str =
    "a new version may be being published right now, try again in a few minutes";

/// Runs `attempt`, and again after each of `delays` while the signature does
/// not match. Only a mismatch after the last delay is an error, then with
/// [`PUBLISHING_HINT`]. Example: old manifest + new signature, then both new
/// 10 s later: `Ok`.
async fn retry_bad_signature<T, F, Fut>(delays: &[Duration], mut attempt: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, SetError>>,
{
    for delay in delays {
        match attempt().await {
            Err(e @ SetError::BadSignature { .. }) => {
                warn!("{e}, checking again in {} s", delay.as_secs());
            }
            other => return other.map_err(String::from),
        }
        tokio::time::sleep(*delay).await;
    }
    attempt().await.map_err(|e| match e {
        SetError::BadSignature { .. } => format!("{e} ({PUBLISHING_HINT})"),
        e => e.to_string(),
    })
}

/// Whether a check error is the publishing race (see [`PUBLISHING_HINT`]).
fn is_publishing_race(error: &str) -> bool {
    error.ends_with(&format!("({PUBLISHING_HINT})"))
}

/// Checks every kind, one after the other.
async fn check_all(delays: &[Duration]) -> CheckResult {
    let mut result = CheckResult {
        found: Vec::new(),
        errors: Vec::new(),
    };
    for kind in SetKind::ALL {
        match retry_bad_signature(delays, || fetch_newer(kind)).await {
            Ok(found) => result.found.extend(found),
            Err(e) => {
                warn!("Update check of the {} failed: {e}", kind.spec().name);
                result.errors.push(format!("{}: {e}", kind.spec().name));
            }
        }
    }
    result
}

/// Whether the automatic check may run: only once the user agreed to it, on
/// the first launch question or with the toggle.
fn startup_check_allowed(settings: &AppSettings) -> bool {
    settings.medical_data_update_asked && settings.medical_data_update_check
}

/// The first launch question is due until the user answered it, including
/// on installs from before the question existed.
fn question_due(settings: &AppSettings) -> bool {
    !settings.medical_data_update_asked
}

/// The answer to the first launch question, or the toggle: both count as
/// the user's choice.
fn apply_check_choice(settings: &mut AppSettings, enabled: bool) {
    settings.medical_data_update_check = enabled;
    settings.medical_data_update_asked = true;
}

/// The automatic check (`daily_checks`: after the model loaded, then once a
/// day): looks for newer sets and tells the frontend, which asks the user,
/// or tells it the check failed (the notice shows once per launch). Does
/// nothing until the user agreed to the check, in builds without a public
/// key, or while a check or an install runs. Skipped versions are not
/// offered.
pub fn check_automatically(app: &AppHandle) {
    let settings = crate::settings::load_settings(app);
    if startup_check_allowed(&settings) {
        check_in_background(app, settings);
    }
}

/// The check of `check_automatically`, without asking whether the user
/// agreed (they did, or clicked "Check now").
fn check_in_background(app: &AppHandle, mut settings: AppSettings) {
    if !data_set::is_available()
        || INSTALLING.load(Ordering::Acquire)
        || CHECKING.swap(true, Ordering::AcqRel)
    {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = check_all(&AUTOMATIC_RETRY_DELAYS).await;
        let report = result.report();
        history().record(report.clone(), true);
        let found: Vec<Pending> = result
            .found
            .into_iter()
            .filter(|p| p.manifest.version != *p.kind.skipped(&mut settings))
            .collect();
        if let Some(offer) = offer_of(&found, |_| true) {
            offer_again(found);
            if let Err(e) = app.emit(OFFER_EVENT, offer) {
                warn!("Could not announce the data update: {e}");
            }
        } else if matches!(report.outcome, CheckOutcome::Failed { .. }) {
            if let Err(e) = app.emit(CHECK_FAILED_EVENT, ()) {
                warn!("Could not announce the failed data check: {e}");
            }
        }
        CHECKING.store(false, Ordering::Release);
    });
}

/// The newer sets `found` replace the pending ones, all to be asked about,
/// keeping the files already downloaded for the review of the same version.
fn offer_again(found: Vec<Pending>) {
    replace_pending(found, true);
}

fn replace_pending(found: Vec<Pending>, prompt: bool) {
    let mut pending = pending();
    let old = std::mem::take(&mut *pending);
    *pending = found
        .into_iter()
        .map(|new| {
            let staged = old
                .iter()
                .find(|p| p.is(&new.set_version()))
                .and_then(|p| p.staged.clone());
            Pending {
                prompt,
                staged,
                ..new
            }
        })
        .collect();
}

/// The update found at startup, while the user has not answered it.
pub fn startup_offer() -> Option<UpdateOffer> {
    offer_of(pending().iter(), |p| p.prompt)
}

/// Why an automatic check failed, returned once per launch so the notice is
/// never shown twice.
pub fn take_check_failure() -> Option<String> {
    history().take_failure_notice()
}

/// "Not now": asked again at the next automatic check (next launch, or a
/// day later if the app stays open).
pub fn dismiss_offer() {
    for p in pending().iter_mut() {
        p.prompt = false;
    }
}

/// "Skip this version": the offered `sets` are not offered at startup
/// again, newer ones will be.
pub fn skip_versions(app: &AppHandle, sets: &[SetVersion]) -> Result<(), String> {
    dismiss_offer();
    let mut settings = crate::settings::load_settings(app);
    for set in sets {
        *set.kind.skipped(&mut settings) = set.version.clone();
    }
    crate::settings::save_settings(app, &settings)
}

/// "Check now" in the settings: also offers skipped versions. When a new
/// version is still being published (signature and manifest from two
/// uploads), the error says so and a background check keeps trying, then
/// opens the update dialog (`OFFER_EVENT`) once the files match.
pub async fn check_now(app: &AppHandle) -> Result<Option<UpdateOffer>, String> {
    // Plumed fork: an administrator's policy.json can forbid every check.
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::MedicalDataUpdates, true)?;
    let result = check_all(&MANUAL_RETRY_DELAYS).await;
    history().record(result.report(), false);
    if result.found.is_empty() && !result.errors.is_empty() {
        if result.errors.iter().any(|e| is_publishing_race(e)) {
            check_in_background(app, crate::settings::load_settings(app));
        }
        return Err(result.errors.join("; "));
    }
    let offer = offer_of(&result.found, |_| true);
    replace_pending(result.found, false);
    Ok(offer)
}

/// The download progress of every set of one click.
struct DownloadProgress<'a> {
    app: &'a AppHandle,
    downloaded: u64,
    total: u64,
    last_percent: Option<u64>,
}

impl DownloadProgress<'_> {
    /// Negative when a failed attempt takes its bytes back.
    fn add(&mut self, bytes: i64) {
        self.downloaded = self.downloaded.saturating_add_signed(bytes);
        let percent = (self.downloaded * 100).checked_div(self.total);
        if percent != self.last_percent {
            self.last_percent = percent;
            let _ = self.app.emit(
                PROGRESS_EVENT,
                Progress {
                    downloaded: self.downloaded,
                    total: self.total,
                },
            );
        }
    }
}

/// Downloads the files of `manifest` into `staging`, checking each one's
/// size and SHA-256 as it arrives.
async fn download_files(
    kind: SetKind,
    manifest: &Manifest,
    staging: &Path,
    progress: &mut DownloadProgress<'_>,
) -> Result<(), String> {
    download_files_from(
        &sources(),
        kind.release(),
        manifest,
        staging,
        &mut |bytes| progress.add(bytes),
    )
    .await
}

/// [`download_files`] from `sources`, staying on the source that worked for
/// the next files. A file failing on one source starts over from the next,
/// and `on_bytes` gets the bytes of the failed attempt back (negative).
async fn download_files_from(
    sources: &[Source],
    release: &str,
    manifest: &Manifest,
    staging: &Path,
    on_bytes: &mut impl FnMut(i64),
) -> Result<(), String> {
    let mut first = 0;
    for file in &manifest.files {
        let mut failures = Failures::default();
        let mut done = false;
        for (at, source) in sources.iter().enumerate().skip(first) {
            match download_file(source, release, file, staging, on_bytes).await {
                Ok(()) => {
                    (first, done) = (at, true);
                    break;
                }
                Err(e) => failures.push(source, e),
            }
        }
        if !done {
            return Err(failures.into_error());
        }
    }
    Ok(())
}

/// Downloads `file` from `source` into `staging`, checked as it arrives.
async fn download_file(
    source: &Source,
    release: &str,
    file: &ManifestFile,
    staging: &Path,
    on_bytes: &mut impl FnMut(i64),
) -> Result<(), String> {
    let url = source.url(release, &file.asset_name());
    let client = crate::utils::http::client(&url, DOWNLOAD_TIMEOUT, USER_AGENT, MAX_REDIRECTS)?;
    let mut staged = StagedFile::create(staging, file, file.published())?;
    let mut received = 0i64;
    let result = fetch(&client, &url, file.download_size(), |chunk| {
        staged.write(chunk)?;
        received += chunk.len() as i64;
        on_bytes(chunk.len() as i64);
        Ok(())
    })
    .await;
    let result = result.and_then(|_| Ok(staged.finish()?));
    if result.is_err() {
        on_bytes(-received);
    }
    result
}

/// Runs one install at a time (download or manual install).
async fn one_install_at_a_time<T, E: From<String>>(
    job: impl std::future::Future<Output = Result<T, E>>,
) -> Result<T, E> {
    if INSTALLING.swap(true, Ordering::AcqRel) {
        return Err(E::from("An install is already running".to_string()));
    }
    let result = job.await;
    INSTALLING.store(false, Ordering::Release);
    result
}

/// Runs `install` off the async runtime, which pushes the kinds it changed,
/// then switches what reads those sets to the new data, live (also when a
/// later set failed).
async fn activate<E>(
    app: &AppHandle,
    install: impl FnOnce(&mut Vec<SetKind>) -> Result<(), E> + Send + 'static,
) -> Result<DataChange, E>
where
    E: From<String> + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut changed = Vec::new();
        let result = install(&mut changed);
        pending().retain(|p| !changed.contains(&p.kind));
        let change = reactivate(&app, &changed);
        result.map(|()| change)
    })
    .await
    .map_err(|e| E::from(e.to_string()))?
}

/// An offered set, downloaded into staging.
struct Staged {
    set: SetVersion,
    dir: PathBuf,
    bytes: Vec<u8>,
    signature: String,
}

/// The offered `sets`, downloaded into staging (or already there), with one
/// progress for all.
async fn staged_offers(app: &AppHandle, sets: &[SetVersion]) -> Result<Vec<Staged>, String> {
    let offered: Vec<(Manifest, Staged, bool)> = {
        let pending = pending();
        sets.iter()
            .map(|set| {
                let p = pending
                    .iter()
                    .find(|p| p.is(set))
                    .ok_or("This update is no longer offered, check again")?;
                let staged = p.staged.clone().filter(|dir| dir.is_dir());
                Ok((
                    p.manifest.clone(),
                    Staged {
                        set: set.clone(),
                        dir: staged.clone().unwrap_or_default(),
                        bytes: p.bytes.clone(),
                        signature: p.signature.clone(),
                    },
                    staged.is_some(),
                ))
            })
            .collect::<Result<_, &str>>()?
    };
    let mut progress = DownloadProgress {
        app,
        downloaded: 0,
        total: offered
            .iter()
            .filter(|(_, _, done)| !done)
            .map(|(manifest, _, _)| manifest.total_size())
            .sum(),
        last_percent: None,
    };
    let mut staged = Vec::new();
    for (manifest, mut set, done) in offered {
        if !done {
            let kind = set.set.kind;
            set.dir = with_kind!(kind, K => data_set::new_staging::<K>())?;
            if let Err(e) = download_files(kind, &manifest, &set.dir, &mut progress).await {
                let _ = std::fs::remove_dir_all(&set.dir);
                return Err(e);
            }
            if let Some(p) = pending().iter_mut().find(|p| p.is(&set.set)) {
                p.staged = Some(set.dir.clone());
            }
        }
        staged.push(set);
    }
    Ok(staged)
}

/// Downloads, verifies, installs and activates the offered `sets`.
pub async fn download(app: &AppHandle, sets: &[SetVersion]) -> Result<DataChange, String> {
    one_install_at_a_time(async {
        let staged = staged_offers(app, sets).await?;
        activate(app, move |changed| {
            for s in staged {
                let (kind, version) = (s.set.kind, &s.set.version);
                with_kind!(kind, K => data_set::install::<K>(&s.dir, version, &s.bytes, &s.signature).map(drop))?;
                changed.push(kind);
            }
            Ok(())
        })
        .await
    })
    .await
}

/// "Review the changes": downloads the offered `sets` without installing
/// them and lists what they change compared with the data in use.
pub async fn preview(app: &AppHandle, sets: &[SetVersion]) -> Result<Vec<FileDiff>, String> {
    one_install_at_a_time(async {
        let staged = staged_offers(app, sets).await?;
        tauri::async_runtime::spawn_blocking(move || {
            let mut diffs = Vec::new();
            for s in staged {
                let (kind, version) = (s.set.kind, &s.set.version);
                diffs.extend(with_kind!(kind, K => data_set::preview::<K>(
                    &s.dir,
                    version,
                    &s.bytes,
                    &s.signature
                ))?);
            }
            Ok(diffs)
        })
        .await
        .map_err(|e| e.to_string())?
    })
    .await
}

/// Whether the files the user picked hold a set of `kind` (a manifest of it,
/// whatever its file name).
fn is_picked(kind: SetKind, paths: &[PathBuf]) -> bool {
    data_set::holds_manifest(kind.spec(), paths)
}

/// "Install a downloaded update": verifies and activates the sets among the
/// files the user picked (the release assets downloaded with a browser).
/// Without any manifest, the medical data install tells which is missing.
pub async fn install_picked(app: &AppHandle, paths: Vec<PathBuf>) -> Result<DataChange, SetError> {
    crate::admin::policy::current().check_rules_install()?;
    one_install_at_a_time(activate(app, move |changed| {
        let mut kinds: Vec<SetKind> = SetKind::ALL
            .into_iter()
            .filter(|kind| is_picked(*kind, &paths))
            .collect();
        if kinds.is_empty() {
            kinds.push(SetKind::Medical);
        }
        for kind in kinds {
            with_kind!(kind, K => data_set::install_picked::<K>(&paths).map(drop))?;
            changed.push(kind);
        }
        Ok(())
    }))
    .await
}

/// At launch, installs the sets found in the administrator's `rules_folder`
/// (policy), with the same checks as [`install_picked`]: only sets signed
/// by Plumed and newer than the data in use are installed. Called after
/// `data_set::init` and before the lists are first used, so nothing needs
/// switching.
pub fn install_admin_folder() {
    let Some(folder) = crate::admin::policy::current().rules_folder.as_deref() else {
        return;
    };
    let installed = install_from_folder(Path::new(folder), crate::admin::admin::check_trusted);
    match installed {
        Err(e) => report(
            log::Level::Error,
            format!("Administrator rules folder refused: {e}"),
        ),
        Ok(results) => {
            for (kind, result) in results {
                match result {
                    Ok(()) => info!("Administrator rules folder: {kind:?} set installed"),
                    Err(e @ SetError::NotNewer { .. }) => {
                        info!("Administrator rules folder: {kind:?} set not installed: {e:?}")
                    }
                    Err(e) => report(
                        log::Level::Warn,
                        format!("Administrator rules folder: {kind:?} set refused: {e:?}"),
                    ),
                }
            }
        }
    }
}

/// How the install of each kind found in the administrator rules folder went.
type FolderInstall = Vec<(SetKind, Result<(), SetError>)>;

/// Installs each kind whose manifest is among the trusted files of `dir`
/// (not recursive; an untrusted file is skipped, an untrusted folder is an
/// error), and tells how each went.
fn install_from_folder(
    dir: &Path,
    check: impl Fn(&Path) -> Result<(), String>,
) -> Result<FolderInstall, String> {
    check(dir)?;
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {
            continue;
        }
        match check(&path) {
            Ok(()) => paths.push(path),
            Err(e) => report(
                log::Level::Warn,
                format!("Administrator rules folder: file skipped: {e}"),
            ),
        }
    }
    Ok(SetKind::ALL
        .into_iter()
        .filter(|kind| is_picked(*kind, &paths))
        .map(|kind| {
            (
                kind,
                with_kind!(kind, K => data_set::install_picked::<K>(&paths).map(drop)),
            )
        })
        .collect())
}

/// "Return to the bundled data": deletes every downloaded set, of each kind.
pub async fn reset(app: &AppHandle) -> Result<DataChange, String> {
    activate(app, |changed| {
        for kind in SetKind::ALL {
            with_kind!(kind, K => data_set::reset::<K>().map(drop))?;
            changed.push(kind);
        }
        Ok(())
    })
    .await
}

/// Switches what reads the `changed` sets to them: the drug rules and the
/// engine lists, the seeded dictation rules.
fn reactivate(app: &AppHandle, changed: &[SetKind]) -> DataChange {
    let orphaned_edits = switch_sets(
        changed,
        || super::reactivate(app),
        || crate::formatting_rules::update_default_rules(app),
    );
    DataChange {
        version: SetKind::Medical.active_version(),
        dictation_version: SetKind::Dictation.active_version(),
        orphaned_edits,
    }
}

/// Runs the switch of each changed set only (`medical` returns the orphaned
/// edits); a failed dictation switch is logged and keeps the medical count.
fn switch_sets(
    changed: &[SetKind],
    medical: impl FnOnce() -> usize,
    dictation: impl FnOnce() -> Result<(), String>,
) -> usize {
    let orphaned_edits = match changed.contains(&SetKind::Medical) {
        true => medical(),
        false => 0,
    };
    if changed.contains(&SetKind::Dictation) {
        if let Err(e) = dictation() {
            warn!("Dictation rules not updated: {e}");
        }
    }
    orphaned_edits
}

/// What the settings show about the downloadable sets.
#[derive(Debug, Clone, Serialize)]
pub struct DataStatus {
    /// Updates are possible in this build (public key set at build time).
    pub available: bool,
    pub bundled_version: &'static str,
    pub downloaded_version: Option<String>,
    pub dictation_bundled_version: &'static str,
    pub dictation_downloaded_version: Option<String>,
    /// The startup check runs (the user agreed to it).
    pub check_enabled: bool,
    /// The last check of this launch, `None` before the first one.
    pub last_check: Option<CheckReport>,
}

pub async fn status(app: &AppHandle) -> Result<DataStatus, String> {
    let (downloaded_version, dictation_downloaded_version) =
        tauri::async_runtime::spawn_blocking(|| {
            (
                SetKind::Medical.downloaded_version(),
                SetKind::Dictation.downloaded_version(),
            )
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok(DataStatus {
        available: data_set::is_available(),
        bundled_version: SetKind::Medical.spec().bundled_version,
        downloaded_version,
        dictation_bundled_version: SetKind::Dictation.spec().bundled_version,
        dictation_downloaded_version,
        check_enabled: startup_check_allowed(&crate::settings::load_settings(app)),
        last_check: history().last.clone(),
    })
}

/// Whether to ask, this launch, if the check may run at each start.
pub fn question_due_now(app: &AppHandle) -> bool {
    data_set::is_available() && question_due(&crate::settings::load_settings(app))
}

/// Saves the user's choice (first launch question or toggle). A "yes"
/// checks from the next start on, so this launch shows no second dialog.
pub fn set_check_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    crate::admin::policy::current()
        .check_turn_on(crate::admin::policy::Feature::MedicalDataUpdates, enabled)?;
    let mut settings = crate::settings::load_settings(app);
    apply_check_choice(&mut settings, enabled);
    crate::settings::save_settings(app, &settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_admin_folder_must_be_trusted_and_untrusted_files_are_skipped() {
        let dir = crate::model::store::tests::temp_root();
        let spec = SetKind::Dictation.spec();
        let manifest = dir.join(spec.manifest_file);
        let file = serde_json::json!({
            "version": "2099.01.01.1",
            "model": "any",
            "min_app_version": "0.1.0",
            "files": [{"name": spec.allowed[0], "sha256": "0".repeat(64), "size": 1}],
        });
        std::fs::write(&manifest, file.to_string()).unwrap();
        std::fs::write(dir.join("notes.txt"), "hello").unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();

        let untrusted_folder = install_from_folder(&dir, |path| match path == dir.as_path() {
            true => Err("not trusted".to_string()),
            false => Ok(()),
        });
        assert_eq!(untrusted_folder.unwrap_err(), "not trusted");

        // The only manifest is untrusted, so no set is even tried.
        let skipped = install_from_folder(&dir, |path| match path == manifest.as_path() {
            true => Err("not trusted".to_string()),
            false => Ok(()),
        });
        assert!(skipped.unwrap().is_empty());

        // Trusted, the dictation set is tried (and refused here: unsigned,
        // and no app data folder in a unit test); the medical one is not.
        let tried = install_from_folder(&dir, |_| Ok(())).unwrap();
        assert_eq!(tried.len(), 1);
        assert_eq!(tried[0].0, SetKind::Dictation);
        assert!(tried[0].1.is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn download_links_point_at_every_release_file() {
        let base = "https://github.com/PlumedOrg/Plumed/releases/download";
        assert_eq!(
            download_links(SetKind::Dictation),
            [
                "dictation_rules.csv.gz",
                "dictation_rules_manifest.json",
                "dictation_rules_manifest.json.minisig",
            ]
            .map(|file| format!("{base}/dictation-rules/{file}"))
        );
        let medical = download_links(SetKind::Medical);
        let allowed = SetKind::Medical.spec().allowed.len();
        assert_eq!(medical.len(), allowed + 2);
        assert!(medical[..allowed].iter().all(|url| url.ends_with(".gz")));
        assert!(medical
            .iter()
            .all(|url| url.starts_with(&format!("{base}/medical-data/"))));
    }

    fn bad_signature() -> SetError {
        SetError::BadSignature {
            detail: "The signature verification failed".to_string(),
        }
    }

    /// Runs `retry_bad_signature` with `retries` zero delays on `results`,
    /// one per attempt, and tells how many attempts it made.
    async fn retried(
        retries: usize,
        mut results: Vec<Result<u8, SetError>>,
    ) -> (Result<u8, String>, usize) {
        results.reverse();
        let mut attempts = 0;
        let result = retry_bad_signature(&vec![Duration::ZERO; retries], || {
            attempts += 1;
            let next = results.pop().expect("no attempt left");
            async move { next }
        })
        .await;
        (result, attempts)
    }

    #[tokio::test]
    async fn a_bad_signature_is_checked_again_after_each_delay() {
        assert_eq!(
            retried(1, vec![Err(bad_signature()), Ok(7)]).await,
            (Ok(7), 2)
        );
        // GitHub still serving mixed files after 10 s: the later tries succeed
        let mixed = vec![Err(bad_signature()), Err(bad_signature()), Ok(7)];
        assert_eq!(retried(4, mixed).await, (Ok(7), 3));
        let (twice, attempts) = retried(1, vec![Err(bad_signature()), Err(bad_signature())]).await;
        assert_eq!(attempts, 2);
        assert!(is_publishing_race(&twice.unwrap_err()));
    }

    #[test]
    fn the_automatic_check_waits_minutes_for_a_publish() {
        let total: Duration = AUTOMATIC_RETRY_DELAYS.iter().sum();
        assert!(total >= Duration::from_secs(180), "{total:?}");
    }

    #[test]
    fn a_set_for_a_newer_app_is_no_update() {
        let too_old = Err::<u8, _>(SetError::AppTooOld {
            min_app_version: "99.0.0".to_string(),
        });
        assert!(matches!(
            unless_app_too_old(SetKind::Medical, too_old),
            Ok(None)
        ));
        assert!(matches!(
            unless_app_too_old(SetKind::Medical, Ok(7)),
            Ok(Some(7))
        ));
        assert!(unless_app_too_old::<u8>(SetKind::Medical, Err(bad_signature())).is_err());
    }

    #[tokio::test]
    async fn other_results_are_not_checked_again() {
        assert_eq!(retried(1, vec![Ok(7)]).await, (Ok(7), 1));
        let (result, attempts) = retried(1, vec![Err(SetError::other("offline"))]).await;
        assert_eq!((result, attempts), (Err("offline".to_string()), 1));
    }

    /// `fetch_small` from a host answering `answer` once.
    async fn fetched(answer: Vec<u8>, max: u64) -> Result<Vec<u8>, String> {
        use crate::utils::test_server::one_shot;
        let addr = one_shot(answer, Duration::ZERO).await;
        let url = format!("http://{addr}/manifest.json");
        let client = crate::utils::http::client(&url, CHECK_TIMEOUT, USER_AGENT, 0).unwrap();
        fetch_small(&client, &url, max).await
    }

    #[tokio::test]
    async fn a_host_sending_more_than_the_cap_is_refused() {
        use crate::utils::test_server::{chunked_answer, ok_answer};
        let body = vec![b'x'; 100];
        assert_eq!(fetched(ok_answer(100, &body), 100).await, Ok(body.clone()));
        assert_eq!(fetched(chunked_answer(&body), 100).await, Ok(body.clone()));
        // Announced too big: refused before reading the body
        assert!(
            fetched(ok_answer(101, &[body.as_slice(), b"x"].concat()), 100)
                .await
                .unwrap_err()
                .contains("larger than announced")
        );
        // Too big without announcing it: refused while streaming
        let big = vec![b'x'; 10_000];
        assert!(fetched(chunked_answer(&big), 100)
            .await
            .unwrap_err()
            .contains("larger than announced"));
    }

    /// A source serving `files` under release `rules` (relay paths).
    async fn source(files: Vec<(&str, &[u8])>) -> Source {
        let files = files
            .into_iter()
            .map(|(name, body)| (format!("/releases/download/rules/{name}"), body.to_vec()))
            .collect();
        let addr = crate::utils::test_server::files(files).await;
        Source {
            base: format!("http://{addr}"),
            github: false,
        }
    }

    #[tokio::test]
    async fn the_manifest_comes_from_the_next_source_when_one_fails() {
        let spec = SetKind::Dictation.spec();
        let down = source(vec![]).await;
        let manifest: &[u8] = b"{}";
        let up = source(vec![
            (spec.manifest_file, manifest),
            (spec.signature_file, b"signed"),
        ])
        .await;
        let got = first_manifest(&[down, up], spec, "rules").await;
        assert_eq!(got, Ok((manifest.to_vec(), "signed".to_string())));
    }

    #[tokio::test]
    async fn the_manifest_and_its_signature_never_come_from_two_sources() {
        let spec = SetKind::Dictation.spec();
        let only_manifest = source(vec![(spec.manifest_file, b"{}")]).await;
        let only_signature = source(vec![(spec.signature_file, b"signed")]).await;
        let got = first_manifest(&[only_manifest, only_signature], spec, "rules").await;
        assert!(got.is_err(), "{got:?}");
    }

    #[tokio::test]
    async fn each_file_is_downloaded_from_the_first_source_serving_it() {
        let (a, b): (&[u8], &[u8]) = (b"first file", b"second file");
        let entry = |name: &str, body: &[u8]| ManifestFile {
            name: name.to_string(),
            sha256: data_set::manifest::sha256_hex(body),
            size: body.len() as u64,
            gzip: None,
        };
        let manifest = Manifest {
            version: "2026.12.03.1".to_string(),
            model: String::new(),
            min_app_version: "0.1.0".to_string(),
            notes: String::new(),
            files: vec![entry("a.csv", a), entry("b.csv", b)],
        };
        // The first source serves a corrupted first file, so its bytes are
        // counted, then taken back.
        let corrupted = source(vec![("a.csv", b"first fiLe")]).await;
        let good = source(vec![("a.csv", a), ("b.csv", b)]).await;
        let staging = std::env::temp_dir().join(format!("plumed-staging-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&staging).unwrap();
        let mut downloaded = 0i64;
        let result = download_files_from(
            &[corrupted, good],
            "rules",
            &manifest,
            &staging,
            &mut |bytes| downloaded += bytes,
        )
        .await;
        let written = (
            std::fs::read(staging.join("a.csv")),
            std::fs::read(staging.join("b.csv")),
        );
        std::fs::remove_dir_all(&staging).unwrap();
        assert_eq!(result, Ok(()));
        assert_eq!(written.0.unwrap(), a);
        assert_eq!(written.1.unwrap(), b);
        assert_eq!(downloaded, (a.len() + b.len()) as i64);
    }

    #[tokio::test]
    async fn a_file_no_source_serves_fails_the_download_with_every_error() {
        let manifest = Manifest {
            version: "2026.12.03.1".to_string(),
            model: String::new(),
            min_app_version: "0.1.0".to_string(),
            notes: String::new(),
            files: vec![ManifestFile {
                name: "a.csv".to_string(),
                sha256: data_set::manifest::sha256_hex(b"x"),
                size: 1,
                gzip: None,
            }],
        };
        let (one, two) = (source(vec![]).await, source(vec![]).await);
        let bases = (one.base.clone(), two.base.clone());
        let staging = std::env::temp_dir().join(format!("plumed-staging-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&staging).unwrap();
        let result =
            download_files_from(&[one, two], "rules", &manifest, &staging, &mut |_| {}).await;
        std::fs::remove_dir_all(&staging).unwrap();
        let error = result.unwrap_err();
        assert!(
            error.contains(&bases.0) && error.contains(&bases.1),
            "{error}"
        );
    }

    #[test]
    fn no_check_before_the_user_answered() {
        let fresh = AppSettings::default();
        assert!(question_due(&fresh));
        assert!(!startup_check_allowed(&fresh));

        // An install from before the question: the check was on by default.
        let older: AppSettings =
            serde_json::from_str(r#"{"medical_data_update_check": true}"#).unwrap();
        assert!(question_due(&older));
        assert!(!startup_check_allowed(&older));

        let mut agreed = older.clone();
        apply_check_choice(&mut agreed, true);
        assert!(!question_due(&agreed));
        assert!(startup_check_allowed(&agreed));

        let mut refused = fresh;
        apply_check_choice(&mut refused, false);
        assert!(!question_due(&refused));
        assert!(!startup_check_allowed(&refused));
    }

    fn report(outcome: CheckOutcome) -> CheckReport {
        CheckReport {
            checked_at: 1,
            outcome,
        }
    }

    fn failed(error: &str) -> CheckOutcome {
        CheckOutcome::Failed {
            error: error.to_string(),
        }
    }

    #[test]
    fn the_failure_notice_is_given_once_per_launch() {
        let mut history = CheckHistory::default();
        assert_eq!(history.take_failure_notice(), None);

        // "Check now" shows its own error, no notice.
        history.record(report(failed("offline")), false);
        assert_eq!(history.take_failure_notice(), None);
        assert_eq!(history.last, Some(report(failed("offline"))));

        history.record(report(failed("timeout")), true);
        assert_eq!(history.take_failure_notice().as_deref(), Some("timeout"));
        assert_eq!(history.take_failure_notice(), None);

        // Never twice in a launch.
        history.record(report(failed("again")), true);
        assert_eq!(history.take_failure_notice(), None);

        history.record(report(CheckOutcome::UpToDate), false);
        assert_eq!(history.last, Some(report(CheckOutcome::UpToDate)));
    }

    fn pending(kind: SetKind, version: &str) -> Pending {
        Pending {
            kind,
            manifest: Manifest {
                version: version.to_string(),
                model: String::new(),
                min_app_version: String::new(),
                notes: String::new(),
                files: Vec::new(),
            },
            bytes: Vec::new(),
            signature: String::new(),
            prompt: false,
            staged: None,
        }
    }

    fn set(kind: SetKind, version: &str) -> SetVersion {
        SetVersion {
            kind,
            version: version.to_string(),
        }
    }

    /// A set found is offered even when the check of the other kind failed
    /// (say the dictation rules release is missing): only "nothing found"
    /// with an error is a failure.
    #[test]
    fn a_check_fails_only_when_nothing_was_found() {
        let outcome = |found: Vec<Pending>, errors: &[&str]| {
            CheckResult {
                found,
                errors: errors.iter().map(|e| e.to_string()).collect(),
            }
            .report()
            .outcome
        };
        assert_eq!(
            outcome(vec![pending(SetKind::Medical, "2099.01.01")], &["404"]),
            CheckOutcome::UpdateFound {
                found: vec![set(SetKind::Medical, "2099.01.01")]
            }
        );
        assert_eq!(outcome(vec![], &[]), CheckOutcome::UpToDate);
        assert_eq!(outcome(vec![], &["a", "b"]), failed("a; b"));
    }

    #[test]
    fn skipped_versions_are_per_kind() {
        let mut settings = AppSettings::default();
        *SetKind::Dictation.skipped(&mut settings) = "2099.01.01".to_string();
        assert_eq!(settings.dictation_rules_skipped_version, "2099.01.01");
        assert_eq!(SetKind::Medical.skipped(&mut settings), "");
    }

    /// The frontend sends back the parts of the offer: extra fields ignored.
    #[test]
    fn offer_parts_are_read_back_as_sets() {
        let part = serde_json::to_value(pending(SetKind::Dictation, "2099.01.01").part()).unwrap();
        assert_eq!(part["kind"], "dictation");
        let back: SetVersion = serde_json::from_value(part).unwrap();
        assert_eq!(back, set(SetKind::Dictation, "2099.01.01"));
    }

    #[test]
    fn a_successful_startup_check_gives_no_notice() {
        let mut history = CheckHistory::default();
        history.record(report(CheckOutcome::UpToDate), true);
        assert_eq!(history.take_failure_notice(), None);
    }

    #[test]
    fn the_live_switch_only_touches_the_changed_sets() {
        use std::cell::Cell;
        let (medical, dictation) = (Cell::new(0), Cell::new(0));
        let run = |changed: &[SetKind], fail: bool| {
            switch_sets(
                changed,
                || {
                    medical.set(medical.get() + 1);
                    3
                },
                || {
                    dictation.set(dictation.get() + 1);
                    match fail {
                        true => Err("disk full".to_string()),
                        false => Ok(()),
                    }
                },
            )
        };
        // only the medical set: its orphaned edits are reported
        assert_eq!(run(&[SetKind::Medical], false), 3);
        assert_eq!((medical.get(), dictation.get()), (1, 0));
        // only the dictation set: no medical reload, no orphaned edits
        assert_eq!(run(&[SetKind::Dictation], false), 0);
        assert_eq!((medical.get(), dictation.get()), (1, 1));
        // both, the dictation switch failing: the medical count survives
        assert_eq!(run(&[SetKind::Medical, SetKind::Dictation], true), 3);
        assert_eq!((medical.get(), dictation.get()), (2, 2));
        // nothing changed: nothing reloads
        assert_eq!(run(&[], false), 0);
        assert_eq!((medical.get(), dictation.get()), (2, 2));
    }
}
