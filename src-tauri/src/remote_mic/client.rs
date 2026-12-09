//! HTTPS client for the Plumed relay (`PhoneMic_server/`), long-poll only.
//! Requests go through the app's HTTP client (`utils::http`), which honors the
//! system proxy (institutional networks often force an HTTP proxy that would
//! break a WebSocket) and, on Windows, falls back to WinHTTP when the proxy
//! wants a Windows login.

use crate::utils::http::{self, Method, Response};
use plumed_relay_protocol::page::{page_path, Asset, PAGE, PAGE_VERSION};
use plumed_relay_protocol::{
    decode, desktop_inbox_path, encode, phone_inbox_path, Frame, MAX_BODY, PROTOCOL_VERSION,
    ROOMS_PATH, SECRET_HEADER, VERSION_PATH,
};
use reqwest::StatusCode;
use serde::Deserialize;
use std::time::Duration;

/// The relay holds a poll `POLL_WAIT_SECS` (25 s): leave room for slow proxies.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// Room closed or unknown (the relay answers 404 for both).
    #[error("room expired")]
    RoomGone,
    #[error("rate limited, retry in {0} s")]
    RateLimited(u64),
    #[error("relay error {0}")]
    Status(StatusCode),
    #[error("invalid answer from the relay: {0}")]
    Invalid(String),
    #[error("network error: {0}")]
    Network(String),
    /// The relay speaks another protocol version (`None`: too old to say).
    #[error("{}", protocol_mismatch_message(.0.as_deref().unwrap_or("?")))]
    ProtocolMismatch(Option<String>),
    /// The relay does not serve our page version: `app_outdated` when it only
    /// has newer ones (update Plumed), else the relay is not up to date.
    #[error("{}", if *app_outdated { PAGE_TOO_OLD } else { PAGE_TOO_NEW })]
    PageMissing { app_outdated: bool },
    /// The relay served a phone page that is not the one embedded in Plumed.
    #[error("{}", PAGE_TAMPERED)]
    PageTampered,
    /// A page file came back in a form no phone would run (a proxy's block
    /// page, an error status for a script): not checked, only logged.
    #[error("phone page not checked: {0}")]
    PageUnverified(String),
}

/// Translation key of a [`ClientError::ProtocolMismatch`] when
/// [`relay_is_newer`]: not suspicious, Plumed just needs an update.
pub const APP_OUTDATED: &str = "The relay uses a newer PhoneMic protocol (v{{relay}}, ours v{{ours}}): update Plumed to use it.";

/// Translation keys of [`ClientError::PageMissing`].
pub const PAGE_TOO_OLD: &str =
    "The relay no longer serves the phone page of this Plumed version: update Plumed to use it.";
pub const PAGE_TOO_NEW: &str = "The relay does not serve the phone page of this Plumed version yet: it is not up to date. Try again later or ask its administrator.";

/// A relay on a newer protocol version than ours means Plumed is out of date.
pub fn relay_is_newer(relay: &str) -> bool {
    match (
        semver::Version::parse(relay),
        semver::Version::parse(PROTOCOL_VERSION),
    ) {
        (Ok(relay), Ok(ours)) => relay > ours,
        _ => false,
    }
}

/// Translation key of [`ClientError::PageTampered`], shown as a warning while
/// the session goes on (see `serve` in session.rs: a proxy on the computer's
/// network, which the phone may not use, alters pages as often as a relay).
pub const PAGE_TAMPERED: &str = "The phone page this computer received from the relay differs from the one built into Plumed. A proxy on this network (common at work) can cause this, and it does not affect a phone on mobile data. Otherwise the relay may be compromised: do not use PhoneMic and report it.";

/// What a phone browser sends, so the page check looks like a phone. Only the
/// headers: the TLS handshake of reqwest (or WinHTTP, on Windows after a
/// fallback) still differs from a browser's (see
/// the threat model in protocol_details.md).
const PHONE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

/// One answer of the page check: `Ok` when the relay served `path` exactly
/// as embedded in Plumed, `PageTampered` when it served something else that a
/// phone would run as the page, `PageUnverified` when no phone would run it
/// (see [`phone_would_run`]), so a filtering proxy's block page does not pass
/// for a compromised relay.
pub fn check_page_answer(
    path: &str,
    status: StatusCode,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<(), ClientError> {
    let Some(asset) = PAGE.iter().find(|a| a.path == path) else {
        return Err(ClientError::PageTampered);
    };
    match (
        status.is_success() && asset.body == body,
        phone_would_run(asset, status, content_type),
    ) {
        (true, _) => Ok(()),
        (false, true) => Err(ClientError::PageTampered),
        (false, false) => Err(ClientError::PageUnverified(format!(
            "{path}: HTTP {}, type {}",
            status.as_u16(),
            content_type.unwrap_or("none")
        ))),
    }
}

/// Whether a phone browser would use this answer as `asset`, so a relay
/// serving it to phones could change the page. Errs on the side of yes.
/// - The HTML (`/`): when typed HTML or XML, or untyped (browsers sniff),
///   whatever the status (an error page renders too).
/// - Scripts: every one is a module (`<script type="module">`, `import`,
///   `audioWorklet.addModule`), which browsers only run from an ok status
///   with a JavaScript type.
/// - The stylesheet: when typed `text/css` (the page is in standards mode).
fn phone_would_run(asset: &Asset, status: StatusCode, content_type: Option<&str>) -> bool {
    let essence = content_type
        .map(|t| {
            t.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    match asset.content_type.split(';').next().unwrap_or("") {
        "text/html" => essence.is_empty() || essence.contains("html") || essence.contains("xml"),
        "text/css" => essence == "text/css",
        _ => status.is_success() && essence.contains("script"),
    }
}

/// Translation key of [`ClientError::ProtocolMismatch`], `{{relay}}` and
/// `{{ours}}` filled by the interface (`Snapshot::error_params`).
pub const PROTOCOL_MISMATCH: &str = "The relay is serving encryption protocol v{{relay}} and our version is v{{ours}}, so we can't use it. Backward compatibility of the protocol is not supported on purpose, to reduce the attack surface.";

fn protocol_mismatch_message(relay: &str) -> String {
    PROTOCOL_MISMATCH
        .replace("{{relay}}", relay)
        .replace("{{ours}}", PROTOCOL_VERSION)
}

/// `Ok` only when the relay's version answer is exactly ours.
pub fn check_version_answer(status: StatusCode, body: &[u8]) -> Result<(), ClientError> {
    if status == StatusCode::NOT_FOUND {
        // Relays before versioning have no such route
        return Err(ClientError::ProtocolMismatch(None));
    }
    if !status.is_success() {
        return Err(ClientError::Status(status));
    }
    #[derive(Deserialize)]
    struct Answer {
        protocol: String,
        /// Page versions the relay serves (see `page.rs`)
        #[serde(default)]
        pages: Vec<u32>,
    }
    let answer: Answer =
        serde_json::from_slice(body).map_err(|e| ClientError::Invalid(e.to_string()))?;
    match answer.protocol == PROTOCOL_VERSION {
        true if answer.pages.contains(&PAGE_VERSION) => Ok(()),
        // Checked after the protocol: pages of another protocol never match
        true => Err(ClientError::PageMissing {
            app_outdated: answer.pages.iter().any(|v| *v > PAGE_VERSION),
        }),
        // Truncated: the relay is not trusted, its text ends up on screen
        false => Err(ClientError::ProtocolMismatch(Some(
            answer.protocol.chars().take(32).collect(),
        ))),
    }
}

impl From<String> for ClientError {
    /// `utils::http` errors never hold the URL: it names the room and the
    /// phone inbox, and this text ends up in logs and on screen.
    fn from(e: String) -> Self {
        ClientError::Network(e)
    }
}

/// The status of `resp` as a `StatusCode`.
fn status_of(resp: &Response) -> StatusCode {
    StatusCode::from_u16(resp.status()).unwrap_or(StatusCode::BAD_GATEWAY)
}

/// The body of `resp`, refused past `MAX_BODY`: an honest relay never queues
/// more for one inbox, a malicious one must not exhaust our memory.
async fn bounded_body(resp: Response) -> Result<Vec<u8>, ClientError> {
    resp.bytes_up_to(MAX_BODY as u64)
        .await?
        .ok_or_else(|| ClientError::Invalid("answer too large".to_string()))
}

/// A room on the relay: its id and the secret of each side. Only the phone
/// secret goes into the QR link.
#[derive(Clone, Deserialize)]
pub struct Room {
    #[serde(rename = "room")]
    pub id: String,
    #[serde(rename = "desktop")]
    pub desktop_secret: String,
    #[serde(rename = "phone")]
    pub phone_secret: String,
}

#[derive(Clone)]
pub struct RelayClient {
    http: http::Client,
    origin: String,
    timeout: Duration,
}

/// `https://turn.plumed.fr/` -> `https://turn.plumed.fr`. Plain http is only
/// accepted for a relay on this machine (development and tests).
pub fn origin_of(server_url: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(server_url.trim()).map_err(|e| e.to_string())?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match (url.scheme(), url.host_str()) {
        ("https", Some(_)) => Ok(url.origin().ascii_serialization()),
        ("http", Some(_)) if local => Ok(url.origin().ascii_serialization()),
        _ => Err("the relay URL must be https://".to_string()),
    }
}

/// Plumed's relay, the default `remote_mic_url`.
pub const DEFAULT_RELAY: &str = "https://turn.plumed.fr";

/// The same relay under other domains, tried in order when the default one
/// does not answer (networks blocking the young plumed.fr). Only for the
/// default setting: a relay the user chose is never swapped for ours.
const FALLBACK_RELAYS: [&str; 1] = ["https://phonemic.plumed.olicorne.org"];

/// A relay that does not answer its version within this delay is skipped for
/// the next one (a blocked domain can hang until the 45 s request timeout).
const VERSION_TIMEOUT: Duration = Duration::from_secs(10);

/// Relays to try, in order, for the `remote_mic_url` setting.
pub fn relay_origins(setting: &str) -> Result<Vec<String>, String> {
    let origin = origin_of(setting)?;
    match origin == DEFAULT_RELAY {
        true => Ok(std::iter::once(DEFAULT_RELAY)
            .chain(FALLBACK_RELAYS)
            .map(str::to_owned)
            .collect()),
        false => Ok(vec![origin]),
    }
}

/// The first relay of `origins` speaking our protocol and page version, else
/// the last error (they are the same server, so a protocol answer from the
/// first is repeated by the others).
pub async fn connect(origins: &[String]) -> Result<RelayClient, ClientError> {
    let mut last_error = ClientError::Invalid("no relay".to_string());
    for origin in origins {
        let client = RelayClient::new(origin.clone())?;
        match tokio::time::timeout(VERSION_TIMEOUT, client.check_version()).await {
            Ok(Ok(())) => return Ok(client),
            Ok(Err(e)) => last_error = e,
            Err(_) => last_error = ClientError::Network("timeout".to_string()),
        }
        log::warn!("PhoneMic relay {origin} unusable: {last_error}");
    }
    Err(last_error)
}

/// The link the phone scans:
/// `<origin>/p/<page version>/#<room>.<phone secret>.<desktop public key>.<pairing secret>`,
/// `pairing` being `Pairing::link_key`.
pub fn phone_link(origin: &str, room: &Room, pairing: &str) -> String {
    let page = page_path(PAGE_VERSION, "/");
    format!("{origin}{page}#{}.{}.{pairing}", room.id, room.phone_secret)
}

fn status_error(resp: &Response) -> ClientError {
    match status_of(resp) {
        StatusCode::NOT_FOUND => ClientError::RoomGone,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
            let secs = resp
                .header("retry-after")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(5);
            ClientError::RateLimited(secs)
        }
        other => ClientError::Status(other),
    }
}

fn check(resp: Response) -> Result<Response, ClientError> {
    match resp.is_success() {
        true => Ok(resp),
        false => Err(status_error(&resp)),
    }
}

/// The user agent of the relay requests.
const USER_AGENT: &str = "Plumed";

impl RelayClient {
    pub fn new(origin: String) -> Result<Self, ClientError> {
        Self::with_timeout(origin, REQUEST_TIMEOUT)
    }

    /// `new` with another request timeout (tests of a stalling relay).
    pub(super) fn with_timeout(origin: String, timeout: Duration) -> Result<Self, ClientError> {
        let http = Self::client(&origin, timeout, USER_AGENT)?;
        Ok(Self {
            http,
            origin,
            timeout,
        })
    }

    /// Redirects refused (`max_redirects` 0): the room secret header would
    /// follow them to whatever host the relay (or a captive portal) points
    /// at. HTTPS only for an https origin, no cookie store.
    fn client(
        origin: &str,
        timeout: Duration,
        user_agent: &str,
    ) -> Result<http::Client, ClientError> {
        Ok(http::client(origin, timeout, user_agent, 0)?)
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Fetches every file of the phone page like a phone would (a fresh
    /// client, phone headers, no room secret) and compares it with the page
    /// embedded in Plumed. Every file is checked even after an unverified
    /// one, so a tampered file is still caught; each mismatch is logged with
    /// what came back, to tell a proxy from a relay.
    pub async fn check_page(&self) -> Result<(), ClientError> {
        let http = Self::client(&self.origin, self.timeout, PHONE_USER_AGENT)?;
        let headers = [("accept-language", "fr-FR,fr;q=0.9".to_owned())];
        let mut unverified = None;
        for asset in PAGE {
            let url = format!("{}{}", self.origin, page_path(PAGE_VERSION, asset.path));
            let resp = http.get(&url, &headers).await?;
            let status = status_of(&resp);
            let content_type = resp.header("content-type").map(str::to_owned);
            let via_winhttp = resp.via_winhttp();
            let body = bounded_body(resp).await?;
            let checked = check_page_answer(asset.path, status, content_type.as_deref(), &body);
            if checked.is_err() {
                log::warn!(
                    "phone page file {} from {}: HTTP {}, type {}, {} bytes (expected {}), via WinHTTP {via_winhttp}",
                    asset.path,
                    self.origin,
                    status.as_u16(),
                    content_type.as_deref().unwrap_or("none"),
                    body.len(),
                    asset.body.len(),
                );
            }
            match checked {
                Err(e @ ClientError::PageUnverified(_)) => unverified = unverified.or(Some(e)),
                other => other?,
            }
        }
        unverified.map_or(Ok(()), Err)
    }

    /// Refuses a relay on another protocol version (see [`PROTOCOL_VERSION`]).
    pub async fn check_version(&self) -> Result<(), ClientError> {
        let url = format!("{}{}", self.origin, VERSION_PATH);
        let resp = self.http.get(&url, &[]).await?;
        let status = status_of(&resp);
        let body = match status.is_success() {
            true => bounded_body(resp).await?,
            false => Vec::new(),
        };
        check_version_answer(status, &body)
    }

    pub async fn create_room(&self) -> Result<Room, ClientError> {
        let url = format!("{}{}", self.origin, ROOMS_PATH);
        let resp = check(self.http.send(Method::Post, &url, &[], Vec::new()).await?)?;
        serde_json::from_slice(&bounded_body(resp).await?)
            .map_err(|e| ClientError::Invalid(e.to_string()))
    }

    /// Posts frames to the inbox at `path`, proving `secret`.
    pub async fn send_to(
        &self,
        path: &str,
        secret: &str,
        frames: &[Frame],
    ) -> Result<(), ClientError> {
        let url = format!("{}{}", self.origin, path);
        let headers = [
            (SECRET_HEADER, secret.to_owned()),
            ("content-type", "application/octet-stream".to_owned()),
        ];
        let resp = self
            .http
            .send(Method::Post, &url, &headers, encode(frames))
            .await?;
        check(resp).map(|_| ())
    }

    /// Waits up to 25 s for frames in the inbox at `path` (empty: nothing came).
    pub async fn poll_from(&self, path: &str, secret: &str) -> Result<Vec<Frame>, ClientError> {
        let url = format!("{}{}", self.origin, path);
        let headers = [(SECRET_HEADER, secret.to_owned())];
        let resp = check(self.http.get(&url, &headers).await?)?;
        if status_of(&resp) == StatusCode::NO_CONTENT {
            return Ok(Vec::new());
        }
        decode(&bounded_body(resp).await?).map_err(|e| ClientError::Invalid(e.to_string()))
    }

    /// Posts frames to the phone that polls the inbox `tag`.
    pub async fn send(&self, room: &Room, tag: &str, frames: &[Frame]) -> Result<(), ClientError> {
        let path = phone_inbox_path(&room.id, tag);
        self.send_to(&path, &room.desktop_secret, frames).await
    }

    /// Waits for frames from the phones.
    pub async fn poll(&self, room: &Room) -> Result<Vec<Frame>, ClientError> {
        self.poll_from(&desktop_inbox_path(&room.id), &room.desktop_secret)
            .await
    }

    /// Best effort: the relay drops idle rooms anyway.
    pub async fn close(&self, room: &Room) {
        let url = format!("{}{}/{}", self.origin, ROOMS_PATH, room.id);
        let headers = [(SECRET_HEADER, room.desktop_secret.clone())];
        let _ = self
            .http
            .send(Method::Delete, &url, &headers, Vec::new())
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_server::{ok_answer, one_shot};

    #[test]
    fn a_missing_page_tells_which_side_is_out_of_date() {
        let answer = |pages: &str| {
            let body = format!(r#"{{"protocol":"{PROTOCOL_VERSION}","pages":{pages}}}"#);
            check_version_answer(StatusCode::OK, body.as_bytes())
        };
        assert!(answer(&format!("[{PAGE_VERSION}]")).is_ok());
        assert!(answer(&format!("[{}, {PAGE_VERSION}, 999]", PAGE_VERSION - 1)).is_ok());
        assert!(matches!(
            answer("[999]"),
            Err(ClientError::PageMissing { app_outdated: true })
        ));
        assert!(matches!(
            answer(&format!("[{}]", PAGE_VERSION - 1)),
            Err(ClientError::PageMissing {
                app_outdated: false
            })
        ));
        assert!(matches!(
            answer("[]"),
            Err(ClientError::PageMissing {
                app_outdated: false
            })
        ));
    }

    #[test]
    fn only_a_newer_relay_means_plumed_is_out_of_date() {
        assert!(relay_is_newer("999.0.0"));
        assert!(!relay_is_newer("0.0.1"));
        assert!(!relay_is_newer(PROTOCOL_VERSION));
        assert!(!relay_is_newer("garbage"));
    }

    #[test]
    fn only_the_embedded_page_passes_the_check() {
        let index = &PAGE[0];
        let html = Some(index.content_type);
        assert!(check_page_answer(index.path, StatusCode::OK, html, index.body).is_ok());
        let mut tampered = index.body.to_vec();
        tampered.extend_from_slice(b"<script src=//evil.example></script>");
        for (path, status, content_type, body) in [
            (index.path, StatusCode::OK, html, &tampered[..]),
            (index.path, StatusCode::NOT_FOUND, html, index.body),
            // An error page still renders, and untyped HTML is sniffed
            (index.path, StatusCode::FORBIDDEN, html, &tampered[..]),
            (index.path, StatusCode::OK, None, &tampered[..]),
            ("/unknown.js", StatusCode::OK, html, index.body),
        ] {
            assert!(
                matches!(
                    check_page_answer(path, status, content_type, body),
                    Err(ClientError::PageTampered)
                ),
                "{path} {status} {content_type:?}"
            );
        }
    }

    /// What no phone would run as the page (a proxy blocking a script) is not
    /// taken for a compromised relay; what a phone would run still is.
    #[test]
    fn a_page_file_no_phone_would_run_is_unverified_not_tampered() {
        let script = PAGE.iter().find(|a| a.path == "/app.js").unwrap();
        let css = PAGE.iter().find(|a| a.path == "/style.css").unwrap();
        let block = b"<html>Blocked by your organization</html>".as_slice();
        let html = Some("text/html; charset=utf-8");
        for (asset, status, content_type) in [
            (script, StatusCode::FORBIDDEN, html),
            (script, StatusCode::OK, html),
            (script, StatusCode::OK, None),
            (script, StatusCode::FORBIDDEN, Some(script.content_type)),
            (css, StatusCode::FORBIDDEN, html),
            (&PAGE[0], StatusCode::FORBIDDEN, Some("text/plain")),
        ] {
            let checked = check_page_answer(asset.path, status, content_type, block);
            assert!(
                matches!(checked, Err(ClientError::PageUnverified(_))),
                "{} {status} {content_type:?}: {checked:?}",
                asset.path
            );
        }
        let mut tampered = script.body.to_vec();
        tampered.extend_from_slice(b"fetch('//evil.example');");
        for content_type in ["text/javascript", "application/javascript; charset=utf-8"] {
            assert!(matches!(
                check_page_answer(script.path, StatusCode::OK, Some(content_type), &tampered),
                Err(ClientError::PageTampered)
            ));
        }
        assert!(matches!(
            check_page_answer(css.path, StatusCode::FORBIDDEN, Some("text/css"), block),
            Err(ClientError::PageTampered)
        ));
    }

    #[test]
    fn only_the_exact_protocol_version_is_accepted() {
        let ok = format!(r#"{{"protocol":"{PROTOCOL_VERSION}","pages":[{PAGE_VERSION}]}}"#);
        assert!(check_version_answer(StatusCode::OK, ok.as_bytes()).is_ok());
        let other = check_version_answer(StatusCode::OK, br#"{"protocol":"99.0.0"}"#);
        assert!(matches!(other, Err(ClientError::ProtocolMismatch(Some(v))) if v == "99.0.0"));
        let message = check_version_answer(StatusCode::OK, br#"{"protocol":"99.0.0"}"#)
            .unwrap_err()
            .to_string();
        assert!(message.contains("v99.0.0") && message.contains(&format!("v{PROTOCOL_VERSION}")));
        assert!(matches!(
            check_version_answer(StatusCode::NOT_FOUND, b""),
            Err(ClientError::ProtocolMismatch(None))
        ));
        assert!(matches!(
            check_version_answer(StatusCode::OK, b"not json"),
            Err(ClientError::Invalid(_))
        ));
        let long = format!(r#"{{"protocol":"{}"}}"#, "9".repeat(500));
        assert!(matches!(
            check_version_answer(StatusCode::OK, long.as_bytes()),
            Err(ClientError::ProtocolMismatch(Some(v))) if v.len() == 32
        ));
    }

    #[test]
    fn origin_is_normalized_and_https_only_except_locally() {
        assert_eq!(
            origin_of("https://turn.plumed.fr/").unwrap(),
            "https://turn.plumed.fr"
        );
        assert_eq!(
            origin_of(" https://Turn.Plumed.fr/x/y ").unwrap(),
            "https://turn.plumed.fr"
        );
        assert_eq!(
            origin_of("https://h.example:8443").unwrap(),
            "https://h.example:8443"
        );
        assert_eq!(
            origin_of("http://127.0.0.1:5174").unwrap(),
            "http://127.0.0.1:5174"
        );
        assert!(origin_of("http://turn.plumed.fr").is_err());
        assert!(origin_of("turn.plumed.fr").is_err());
    }

    #[test]
    fn only_the_default_relay_falls_back_to_its_other_domains() {
        assert_eq!(
            relay_origins("https://turn.plumed.fr/").unwrap(),
            [
                "https://turn.plumed.fr",
                "https://phonemic.plumed.olicorne.org"
            ]
        );
        // A relay the user chose is never swapped for ours
        assert_eq!(
            relay_origins("https://relay.example.org").unwrap(),
            ["https://relay.example.org"]
        );
        assert!(relay_origins("http://turn.plumed.fr").is_err());
    }

    #[tokio::test]
    async fn connect_skips_an_unreachable_relay_for_the_next_one() {
        let body = format!(r#"{{"protocol":"{PROTOCOL_VERSION}","pages":[{PAGE_VERSION}]}}"#);
        let addr = one_shot(ok_answer(body.len(), body.as_bytes()), Duration::ZERO).await;
        // Nothing listens on port 1
        let origins = ["http://127.0.0.1:1".to_string(), format!("http://{addr}")];
        let client = connect(&origins).await.unwrap();
        assert_eq!(client.origin(), origins[1]);
    }

    #[tokio::test]
    async fn connect_reports_the_last_relay_error() {
        let answer = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec();
        let addr = one_shot(answer, Duration::ZERO).await;
        let origins = ["http://127.0.0.1:1".to_string(), format!("http://{addr}")];
        assert!(matches!(
            connect(&origins).await,
            Err(ClientError::ProtocolMismatch(None))
        ));
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let answer = "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:1/api/rooms\r\nContent-Length: 0\r\n\r\n";
        let addr = one_shot(answer.as_bytes().to_vec(), Duration::ZERO).await;
        let client = RelayClient::new(format!("http://{addr}")).unwrap();
        // Followed, the redirect would fail with a network error on port 1
        assert!(matches!(
            client.create_room().await,
            Err(ClientError::Status(StatusCode::TEMPORARY_REDIRECT))
        ));
    }

    #[tokio::test]
    async fn oversized_poll_answers_are_refused() {
        let body = vec![0u8; MAX_BODY + 1];
        let addr = one_shot(ok_answer(body.len(), &body), Duration::ZERO).await;
        let client = RelayClient::new(format!("http://{addr}")).unwrap();
        assert!(matches!(
            client.poll_from("/api/rooms/r/desktop", "s").await,
            Err(ClientError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn oversized_room_answers_are_refused() {
        let body = format!(
            r#"{{"room":"{}","desktop":"d","phone":"p"}}"#,
            "a".repeat(MAX_BODY)
        );
        let mut answer = format!(
            "HTTP/1.1 201 Created\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        answer.extend(body.into_bytes());
        let addr = one_shot(answer, Duration::ZERO).await;
        let client = RelayClient::new(format!("http://{addr}")).unwrap();
        assert!(matches!(
            client.create_room().await,
            Err(ClientError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn network_errors_do_not_name_the_room() {
        // Nothing listens on port 1
        let client = RelayClient::new("http://127.0.0.1:1".to_string()).unwrap();
        let Err(ClientError::Network(text)) =
            client.poll_from("/api/rooms/R00M/desktop", "s").await
        else {
            panic!("expected a network error")
        };
        assert!(!text.contains("R00M"), "{text}");
    }

    #[test]
    fn phone_link_layout() {
        let room = Room {
            id: "AbC-_9".into(),
            desktop_secret: "d3sk".into(),
            phone_secret: "s3cr_et".into(),
        };
        assert_eq!(
            phone_link("https://turn.plumed.fr", &room, "BKEY.PSEC"),
            format!("https://turn.plumed.fr/p/{PAGE_VERSION}/#AbC-_9.s3cr_et.BKEY.PSEC")
        );
    }
}
