//! Connection tests of the bug report: can this computer reach GitHub,
//! Hugging Face and each Plumed relay? Plain GETs with the usual `Plumed`
//! user agent, no identifier, run only while the bug report dialog is open.

use crate::model::catalog::VARIANTS;
use crate::model::download::{relay_bases, update_mirror};
use crate::remote_mic::client::{relay_origins, DEFAULT_RELAY};
use crate::utils::http;
use plumed_relay_protocol::models::{hub_path, HUB_URL};
use plumed_relay_protocol::releases::{ReleaseFile, GITHUB_URL};
use serde::Serialize;
use std::time::{Duration, Instant};

const USER_AGENT: &str = "Plumed";
const TIMEOUT: Duration = Duration::from_secs(10);
/// GitHub and Hugging Face redirect release assets and model files to their
/// download hosts, which a network can block on their own.
const MAX_REDIRECTS: usize = 5;
/// What the relays answer on `/healthz`.
const HEALTHY: &str = "ok";
/// Most of a `/healthz` answer read (a proxy page can be large).
const MAX_HEALTHZ_BODY: u64 = 64 * 1024;

/// What a probe accepts as a working connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    /// Any 2xx answer, body ignored.
    Success,
    /// A 2xx answer whose body is `ok` (a captive portal or a proxy page
    /// answers 200 too).
    Healthy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Probe {
    /// What the user recognizes: the host name.
    host: String,
    url: String,
    expect: Expect,
}

/// The result of one probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Connection {
    pub host: String,
    pub ok: bool,
    pub millis: u64,
    /// Why it failed (`HTTP 403`, `timeout`, the network error).
    pub error: Option<String>,
    /// Whether the answer came through Windows' own HTTP stack (the fallback
    /// for proxies asking for a Windows login, `utils::http`).
    pub via_winhttp: bool,
}

impl Connection {
    /// One line for the report: `ok (120 ms)`, `ok (120 ms, via WinHTTP)`
    /// or `probably blocked: HTTP 403 (80 ms)`.
    pub fn describe(&self) -> String {
        let via = match self.via_winhttp {
            true => ", via WinHTTP",
            false => "",
        };
        match &self.error {
            None => format!("ok ({} ms{via})", self.millis),
            Some(error) => format!("probably blocked: {error} ({} ms{via})", self.millis),
        }
    }
}

fn host_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| url.to_owned())
}

fn probe(url: String, expect: Expect) -> Probe {
    Probe {
        host: host_of(&url),
        url,
        expect,
    }
}

/// Everything Plumed may need to reach, in the order of the report: where
/// app updates and models come from, then the relays (models and updates,
/// then PhoneMic). With an administrator update mirror, GitHub and Hugging
/// Face are never contacted, so only the mirror is tested in their place;
/// with an imposed PhoneMic relay, only that relay is.
fn probes() -> Vec<Probe> {
    let mut list = Vec::new();
    if update_mirror().is_none() {
        list.push(probe(
            format!("{GITHUB_URL}{}", ReleaseFile::LatestJson.github_path()),
            Expect::Success,
        ));
    }
    // The smallest file of the default model, at its pinned revision.
    let variant = &VARIANTS[0];
    let smallest = variant.files.iter().min_by_key(|f| f.size);
    if let Some(file) = smallest.filter(|_| update_mirror().is_none()) {
        let repo = &variant.family.repo;
        list.push(probe(
            format!("{HUB_URL}{}", hub_path(repo.repo, repo.revision, file.path)),
            Expect::Success,
        ));
    }
    let relays = relay_bases().into_iter().map(str::to_owned);
    // The relay the administrator imposes replaces Plumed's PhoneMic relays.
    let phone_relay = crate::admin::policy::current().phone_mic_relay.as_deref();
    let phone_relays = relay_origins(phone_relay.unwrap_or(DEFAULT_RELAY)).unwrap_or_default();
    list.extend(relays.chain(phone_relays).map(|base| {
        probe(
            format!("{}/healthz", base.trim_end_matches('/')),
            Expect::Healthy,
        )
    }));
    list
}

/// Whether `probe` gets through, and whether through WinHTTP: `Ok(via)`,
/// or the error with whether the answer came through WinHTTP.
async fn check(probe: &Probe) -> Result<bool, (String, bool)> {
    let client =
        http::client(&probe.url, TIMEOUT, USER_AGENT, MAX_REDIRECTS).map_err(|e| (e, false))?;
    let response = client.get(&probe.url, &[]).await.map_err(|e| (e, false))?;
    let via = response.via_winhttp();
    if !response.is_success() {
        return Err((format!("HTTP {}", response.status()), via));
    }
    match probe.expect {
        Expect::Success => Ok(via),
        Expect::Healthy => {
            let body = response
                .bytes(MAX_HEALTHZ_BODY)
                .await
                .map_err(|e| (e, via))?;
            match String::from_utf8_lossy(&body).trim() == HEALTHY {
                true => Ok(via),
                false => Err((
                    "unexpected answer (proxy or captive portal?)".to_owned(),
                    via,
                )),
            }
        }
    }
}

async fn run(probe: Probe) -> Connection {
    let started = Instant::now();
    let result = check(&probe).await;
    let millis = started.elapsed().as_millis() as u64;
    let (error, via_winhttp) = match result {
        Ok(via) => (None, via),
        Err((error, via)) => (Some(error), via),
    };
    Connection {
        host: probe.host,
        ok: error.is_none(),
        millis,
        error,
        via_winhttp,
    }
}

/// Runs every probe at once (about `TIMEOUT` at worst), in report order.
pub async fn test_connections() -> Vec<Connection> {
    let handles: Vec<_> = probes()
        .into_iter()
        .map(|p| tauri::async_runtime::spawn(run(p)))
        .collect();
    let mut connections = Vec::with_capacity(handles.len());
    for handle in handles {
        if let Ok(connection) = handle.await {
            connections.push(connection);
        }
    }
    connections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_cover_github_hugging_face_and_every_relay() {
        let hosts: Vec<String> = probes().into_iter().map(|p| p.host).collect();
        assert_eq!(hosts[0], "github.com");
        assert_eq!(hosts[1], "huggingface.co");
        for base in relay_bases()
            .into_iter()
            .map(str::to_owned)
            .chain(relay_origins(DEFAULT_RELAY).unwrap())
        {
            assert!(hosts.contains(&host_of(&base)), "{base} is not tested");
        }
    }

    #[test]
    fn relays_are_tested_on_healthz() {
        for p in probes().into_iter().skip(2) {
            assert!(p.url.ends_with("/healthz"), "{}", p.url);
            assert_eq!(p.expect, Expect::Healthy);
        }
    }

    #[test]
    fn describes_results() {
        let ok = Connection {
            host: "github.com".into(),
            ok: true,
            millis: 120,
            error: None,
            via_winhttp: false,
        };
        assert_eq!(ok.describe(), "ok (120 ms)");
        let windows = Connection {
            via_winhttp: true,
            ..ok.clone()
        };
        assert_eq!(windows.describe(), "ok (120 ms, via WinHTTP)");
        let blocked = Connection {
            ok: false,
            error: Some("HTTP 403".into()),
            ..ok
        };
        assert_eq!(blocked.describe(), "probably blocked: HTTP 403 (120 ms)");
    }

    /// A relay behind a proxy page answering 200 is not healthy.
    #[tokio::test]
    async fn healthz_needs_ok() {
        use crate::utils::test_server::files;
        for (body, healthy) in [("ok\n", true), ("<html>login</html>", false)] {
            let addr = files(vec![("/healthz".into(), body.into())]).await;
            let probe = probe(format!("http://{addr}/healthz"), Expect::Healthy);
            assert_eq!(check(&probe).await.is_ok(), healthy, "{body}");
        }
        let addr = files(Vec::new()).await;
        let probe = probe(format!("http://{addr}/healthz"), Expect::Healthy);
        assert_eq!(check(&probe).await, Err(("HTTP 404".to_owned(), false)));
    }
}
