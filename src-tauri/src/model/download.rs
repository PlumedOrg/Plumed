//! Downloads one catalog variant into the model store (Plumed fork, written
//! with Claude Code). Each file goes to `<name>.partial`, resumed with an
//! HTTP Range request after an interruption, checked for its size and
//! SHA-256, then renamed into place; the `model.json` marker comes last.
//!
//! Hugging Face first (redirects only to its own https hosts), then the
//! Plumed relays (`DEFAULT_RELAY_URLS`, in order, or `PLUMED_MODEL_RELAY_URL`
//! alone) when the hub fails, with retries and backoff on each.

use super::catalog::{ModelFile, Variant};
use super::store::{self, Source};
use crate::utils::verified_file::{file_sha256, VerifiedFile, VerifyError};
use plumed_relay_protocol::models::{allowed_hub_host, hub_path, relay_path, HUB_URL};
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// No version, no system: nothing tells users apart.
const USER_AGENT: &str = "Plumed";
/// The same relay under two domains, tried in order: a young domain like
/// plumed.fr is blocked by some hospital networks.
const DEFAULT_RELAY_URLS: [&str; 2] = [
    "https://models.plumed.fr",
    "https://models.plumed.olicorne.org",
];
/// Set at build time to use only another relay (a test deployment).
const RELAY_URL_OVERRIDE: Option<&str> = option_env!("PLUMED_MODEL_RELAY_URL");
/// Tries per source and file before moving on.
const ATTEMPTS: u32 = 3;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
/// Free space kept beyond the download (logs, settings, the OS).
const SPACE_MARGIN: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DownloadError {
    /// Neither source could be reached, or both kept failing.
    Network {
        detail: String,
    },
    DiskSpace {
        needed: u64,
        available: u64,
    },
    /// A file downloaded whole did not have its published hash.
    Checksum {
        file: String,
    },
    Cancelled,
    /// Another download is running.
    Busy,
    /// The variant is not in the catalog or cannot run yet.
    Unavailable,
    Io {
        detail: String,
    },
}

impl DownloadError {
    fn io(e: impl std::fmt::Display) -> Self {
        Self::Io {
            detail: e.to_string(),
        }
    }

    /// What went wrong with one source, for `Endpoints::every_source_failed`.
    fn short(&self) -> String {
        match self {
            Self::Network { detail } => detail.clone(),
            Self::Checksum { file } => format!("{file} damaged"),
            other => format!("{other:?}"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub variant: &'static str,
    pub downloaded: u64,
    pub total: u64,
    /// Bytes per second, smoothed.
    pub speed: f64,
    pub source: Source,
}

/// Where the files come from. Tests point both at a local server.
pub struct Endpoints {
    /// Hugging Face, none when the administrator imposes an update mirror.
    pub hub: Option<String>,
    /// Tried in order after the hub.
    pub relays: Vec<String>,
    pub hub_redirect: fn(&reqwest::Url) -> bool,
    /// First retry delay, doubled at each retry.
    pub backoff: Duration,
}

impl Endpoints {
    pub fn public() -> Self {
        Self {
            hub: update_mirror().is_none().then(|| HUB_URL.to_owned()),
            relays: relay_bases().into_iter().map(str::to_owned).collect(),
            hub_redirect: |url| allowed_hub_host(url.scheme(), url.host_str().unwrap_or("")),
            backoff: Duration::from_secs(1),
        }
    }

    /// The base urls of every source: the hub (route 0, when there is one),
    /// then the relays.
    fn bases(&self) -> impl Iterator<Item = &str> {
        self.hub
            .iter()
            .map(String::as_str)
            .chain(self.relays.iter().map(String::as_str))
    }

    /// Route 0 is the hub when there is one, the others are relays.
    fn source_of(&self, route: usize) -> Source {
        match (&self.hub, route) {
            (Some(_), 0) => Source::HuggingFace,
            _ => Source::Relay,
        }
    }

    /// `route`'s base without its scheme (`huggingface.co`), to name it in
    /// error messages.
    fn label(&self, route: usize) -> &str {
        let base = self.bases().nth(route).unwrap_or_default();
        base.split_once("://")
            .map_or(base, |(_, rest)| rest)
            .trim_end_matches('/')
    }

    /// The error once every source gave up on a file: the last source's, but
    /// a network error lists each source's last failure ("huggingface.co:
    /// HTTP 403; models.plumed.fr: timeout; ..."), so a user's screenshot
    /// tells which source failed and how.
    fn every_source_failed(&self, mut failures: Vec<(usize, DownloadError)>) -> DownloadError {
        let detail = failures
            .iter()
            .map(|(route, e)| format!("{}: {}", self.label(*route), e.short()))
            .collect::<Vec<_>>()
            .join("; ");
        match failures.pop() {
            Some((_, DownloadError::Network { .. })) | None => DownloadError::Network { detail },
            Some((_, other)) => other,
        }
    }

    fn url(&self, route: usize, variant: &Variant, file: &ModelFile) -> String {
        let repo = &variant.family.repo;
        let base = self.bases().nth(route).unwrap_or_default();
        let path = match self.source_of(route) {
            Source::HuggingFace => hub_path(repo.repo, repo.revision, file.path),
            // `source_of` never gives `Offline` (a marker value only).
            Source::Relay | Source::Offline => relay_path(repo, file.path),
        };
        format!("{}{path}", base.trim_end_matches('/'))
    }
}

/// The update mirror imposed by the administrator (`policy.json`
/// `update_mirror`): it replaces GitHub, Hugging Face and the Plumed relays.
pub fn update_mirror() -> Option<&'static str> {
    crate::admin::policy::current().update_mirror.as_deref()
}

/// The relay base urls, in order (also used by `app_update` and the rules
/// updates): the administrator's mirror alone when there is one, else this
/// build's relays.
pub fn relay_bases() -> Vec<&'static str> {
    match update_mirror() {
        Some(mirror) => vec![mirror],
        None => relay_urls(RELAY_URL_OVERRIDE),
    }
}

/// The relay base urls: the build-time override alone unless it is empty.
fn relay_urls(over: Option<&'static str>) -> Vec<&'static str> {
    match over.map(str::trim) {
        Some(url) if !url.is_empty() => vec![url],
        _ => DEFAULT_RELAY_URLS.to_vec(),
    }
}

/// Free bytes on the disk holding `dir`, `None` when unknown.
#[cfg(unix)]
fn available_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a valid C string and `stats` a writable statvfs.
    let stats = match unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } {
        0 => unsafe { stats.assume_init() },
        _ => return None,
    };
    #[allow(clippy::unnecessary_cast)] // the field types differ between unixes
    Some(stats.f_bavail as u64 * stats.f_frsize as u64)
}

#[cfg(windows)]
fn available_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` is NUL-terminated, the other outputs may be null.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(any(unix, windows)))]
fn available_space(_dir: &Path) -> Option<u64> {
    None
}

fn check_space(root: &Path, variant: &Variant) -> Result<(), DownloadError> {
    let needed = variant.total_size() - store::bytes_on_disk(root, variant) + SPACE_MARGIN;
    match available_space(root) {
        Some(available) if available < needed => {
            Err(DownloadError::DiskSpace { needed, available })
        }
        _ => Ok(()),
    }
}

/// Smooths the speed and limits progress events to a few per second.
struct Meter {
    last: Instant,
    last_bytes: u64,
    speed: f64,
}

impl Meter {
    fn new(now: Instant, bytes: u64) -> Self {
        Self {
            last: now,
            last_bytes: bytes,
            speed: 0.0,
        }
    }

    /// The smoothed speed if an update is due at `now`.
    fn tick(&mut self, now: Instant, bytes: u64) -> Option<f64> {
        let elapsed = now.duration_since(self.last);
        if elapsed < PROGRESS_INTERVAL {
            return None;
        }
        let instant = bytes.saturating_sub(self.last_bytes) as f64 / elapsed.as_secs_f64();
        self.speed = match self.speed {
            s if s > 0.0 => 0.7 * s + 0.3 * instant,
            _ => instant,
        };
        self.last = now;
        self.last_bytes = bytes;
        Some(self.speed)
    }
}

/// What one request attempt ended with.
enum Failure {
    /// Worth another try (network, server error, bad hash of a whole file).
    Retry(DownloadError),
    /// Stop everything (cancelled, local disk error).
    Fatal(DownloadError),
}

struct Job<'a, F: FnMut(Progress)> {
    variant: &'static Variant,
    endpoints: &'a Endpoints,
    /// One client per source, in `Endpoints::bases` order.
    clients: Vec<crate::utils::http::Client>,
    cancel: watch::Receiver<bool>,
    on_progress: F,
    meter: Meter,
    /// Bytes of finished files.
    done: u64,
    /// The source in use (index in `clients`): later files start there.
    route: usize,
}

/// Downloads `variant` into `root` and marks it installed. Returns the
/// source the last file came from.
pub async fn download(
    root: &Path,
    variant: &'static Variant,
    endpoints: &Endpoints,
    cancel: watch::Receiver<bool>,
    on_progress: impl FnMut(Progress),
) -> Result<Source, DownloadError> {
    if !variant.available {
        return Err(DownloadError::Unavailable);
    }
    let dir = store::variant_dir(root, variant);
    std::fs::create_dir_all(&dir).map_err(DownloadError::io)?;
    check_space(root, variant)?;
    let network = |e: String| DownloadError::Network { detail: e };
    let mut job = Job {
        variant,
        endpoints,
        clients: endpoints
            .bases()
            .enumerate()
            .map(|(route, base)| {
                let redirect = (endpoints.source_of(route) == Source::HuggingFace)
                    .then_some(endpoints.hub_redirect);
                crate::utils::http::streaming_client(base, USER_AGENT, redirect)
            })
            .collect::<Result<_, _>>()
            .map_err(network)?,
        cancel,
        on_progress,
        meter: Meter::new(Instant::now(), 0),
        done: 0,
        route: 0,
    };
    for file in variant.files {
        job.fetch_file(&dir, file).await?;
        job.done += file.size;
    }
    let source = endpoints.source_of(job.route);
    store::write_marker(root, variant, source).map_err(DownloadError::io)?;
    Ok(source)
}

impl<F: FnMut(Progress)> Job<'_, F> {
    /// Gets `file` into place, unless it already is (checked by hash).
    async fn fetch_file(&mut self, dir: &Path, file: &ModelFile) -> Result<(), DownloadError> {
        let target = dir.join(file.local_name);
        if target.is_file() {
            match file_sha256(&target) {
                Ok(sha) if sha == file.sha256 => return Ok(()),
                _ => std::fs::remove_file(&target).map_err(DownloadError::io)?,
            }
        }
        let partial = store::partial_path(dir, file.local_name);
        let mut failures = Vec::new();
        // The hub first, then each relay, staying on a relay once there.
        for route in self.route..self.clients.len() {
            self.route = route;
            let mut last_error = None;
            for attempt in 0..ATTEMPTS {
                if attempt > 0 {
                    self.pause(self.endpoints.backoff * 2u32.pow(attempt - 1))
                        .await?;
                }
                match self.attempt(route, file, &partial).await {
                    Ok(()) => return std::fs::rename(&partial, &target).map_err(DownloadError::io),
                    Err(Failure::Fatal(e)) => return Err(e),
                    Err(Failure::Retry(e)) => {
                        log::warn!("Model download of {} failed: {e:?}", file.path);
                        last_error = Some(e);
                    }
                }
            }
            failures.extend(last_error.map(|e| (route, e)));
        }
        Err(self.endpoints.every_source_failed(failures))
    }

    /// Waits `delay` unless cancelled meanwhile.
    async fn pause(&mut self, delay: Duration) -> Result<(), DownloadError> {
        tokio::select! {
            _ = tokio::time::sleep(delay) => Ok(()),
            _ = self.cancel.wait_for(|c| *c) => Err(DownloadError::Cancelled),
        }
    }

    /// One request for the rest of `file`, appended to `partial`.
    async fn attempt(
        &mut self,
        route: usize,
        file: &ModelFile,
        partial: &Path,
    ) -> Result<(), Failure> {
        let fatal_io = |e: std::io::Error| Failure::Fatal(DownloadError::io(e));
        let mut out = VerifiedFile::resume(partial, file.size, file.sha256).map_err(fatal_io)?;
        if out.written() == file.size {
            // A previous run got every byte but failed the check: start over.
            out = VerifiedFile::create(partial, file.size, file.sha256).map_err(fatal_io)?;
        }
        let start = out.written();
        let range = match start {
            0 => Vec::new(),
            _ => vec![("range", format!("bytes={start}-"))],
        };
        let url = self.endpoints.url(route, self.variant, file);
        let client = &self.clients[route];
        let mut response = until_cancelled(&mut self.cancel, client.get(&url, &range)).await?;
        match (response.status(), start) {
            (200, 0) => {}
            // The server ignored the range: take the whole file again.
            (200, _) => {
                out = VerifiedFile::create(partial, file.size, file.sha256).map_err(fatal_io)?
            }
            (206, _) if content_range_starts_at(&response, start) => {}
            (status, _) => {
                return Err(Failure::Retry(DownloadError::Network {
                    detail: format!("HTTP {status}"),
                }))
            }
        }
        while let Some(chunk) = until_cancelled(&mut self.cancel, response.chunk()).await? {
            match out.write(&chunk) {
                Ok(()) => self.report(out.written()),
                Err(e) => return Err(self.write_failure(e, file, partial)),
            }
        }
        out.finish()
            .map_err(|e| self.write_failure(e, file, partial))
    }

    /// A wrong hash or size discards the partial file (the next try starts
    /// over); a disk error stops the download.
    fn write_failure(&self, e: VerifyError, file: &ModelFile, partial: &Path) -> Failure {
        match e {
            VerifyError::Mismatch => {
                let _ = std::fs::remove_file(partial);
                Failure::Retry(DownloadError::Checksum {
                    file: file.path.to_owned(),
                })
            }
            VerifyError::Io(e) => Failure::Fatal(DownloadError::io(e)),
        }
    }

    fn report(&mut self, written_in_file: u64) {
        let downloaded = self.done + written_in_file;
        if let Some(speed) = self.meter.tick(Instant::now(), downloaded) {
            (self.on_progress)(Progress {
                variant: self.variant.id,
                downloaded,
                total: self.variant.total_size(),
                speed,
                source: self.endpoints.source_of(self.route),
            });
        }
    }
}

/// `future`'s result, or `Cancelled` once `cancel` turns true. Not a method:
/// the client it awaits is borrowed from the job.
async fn until_cancelled<T>(
    cancel: &mut watch::Receiver<bool>,
    future: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, Failure> {
    tokio::select! {
        result = future => result.map_err(|detail| Failure::Retry(DownloadError::Network { detail })),
        _ = cancel.wait_for(|c| *c) => Err(Failure::Fatal(DownloadError::Cancelled)),
    }
}

fn content_range_starts_at(response: &crate::utils::http::Response, start: u64) -> bool {
    response
        .header("content-range")
        .is_some_and(|v| v.starts_with(&format!("bytes {start}-")))
}

#[cfg(test)]
mod tests;
