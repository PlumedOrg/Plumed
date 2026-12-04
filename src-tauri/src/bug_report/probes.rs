//! Connection tests of the bug report: can this computer reach GitHub,
//! Hugging Face and each Plumed relay? Plain GETs with the usual `Plumed`
//! user agent, no identifier, run only while the bug report dialog is open.

use crate::model::catalog::VARIANTS;
use crate::model::download::relay_bases;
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
}

impl Connection {
    /// One line for the report: `ok (120 ms)` or
    /// `probably blocked: HTTP 403 (80 ms)`.
    pub fn describe(&self) -> String {
        match &self.error {
            None => format!("ok ({} ms)", self.millis),
            Some(error) => format!("probably blocked: {error} ({} ms)", self.millis),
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
/// then PhoneMic).
fn probes() -> Vec<Probe> {
    let mut list = vec![probe(
        format!("{GITHUB_URL}{}", ReleaseFile::LatestJson.github_path()),
        Expect::Success,
    )];
    // The smallest file of the default model, at its pinned revision.
    let variant = &VARIANTS[0];
    if let Some(file) = variant.files.iter().min_by_key(|f| f.size) {
        let repo = &variant.family.repo;
        list.push(probe(
            format!("{HUB_URL}{}", hub_path(repo.repo, repo.revision, file.path)),
            Expect::Success,
        ));
    }
    let relays = relay_bases().into_iter().map(str::to_owned);
    let phone_relays = relay_origins(DEFAULT_RELAY).unwrap_or_default();
    list.extend(relays.chain(phone_relays).map(|base| {
        probe(
            format!("{}/healthz", base.trim_end_matches('/')),
            Expect::Healthy,
        )
    }));
    list
}

/// The innermost cause of a request error ("dns error: ...", "connection
/// refused"), more telling than reqwest's "error sending request for url".
fn error_text(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return "timeout".to_owned();
    }
    let mut cause: &dyn std::error::Error = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}

async fn check(probe: &Probe) -> Result<(), String> {
    let client = http::client(&probe.url, TIMEOUT, USER_AGENT, MAX_REDIRECTS)?;
    let response = client
        .get(&probe.url)
        .send()
        .await
        .map_err(|e| error_text(&e))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    match probe.expect {
        Expect::Success => Ok(()),
        Expect::Healthy => {
            let body = response.text().await.map_err(|e| error_text(&e))?;
            match body.trim() == HEALTHY {
                true => Ok(()),
                false => Err("unexpected answer (proxy or captive portal?)".to_owned()),
            }
        }
    }
}

async fn run(probe: Probe) -> Connection {
    let started = Instant::now();
    let result = check(&probe).await;
    Connection {
        host: probe.host,
        ok: result.is_ok(),
        millis: started.elapsed().as_millis() as u64,
        error: result.err(),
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
        };
        assert_eq!(ok.describe(), "ok (120 ms)");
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
        assert_eq!(check(&probe).await, Err("HTTP 404".to_owned()));
    }
}
