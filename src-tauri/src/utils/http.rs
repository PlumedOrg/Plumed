//! The HTTP client of the Plumed fork's outgoing requests (medical data
//! updates, speech model downloads, app update listing, bug report connection
//! tests, usage statistics, the PhoneMic relay): HTTPS only for HTTPS urls,
//! no cookie store, a fixed user agent. Written with Claude Code.
//!
//! On Windows, a request reqwest cannot get through (a proxy answering 407
//! because it wants a Windows login, which reqwest cannot give, or a
//! connection error) is sent again once through Windows' own HTTP stack
//! (`utils::winhttp`), with the same redirect rule, and WinHTTP goes first
//! from then on. A GET falls back on any error; a POST or DELETE only when
//! reqwest could not connect or got a 407, so a request that may have reached
//! the server is never sent twice. When both fail the error keeps reqwest's
//! cause and adds what WinHTTP tried: "client error (Connect): tunnel error:
//! proxy authorization required (WinHTTP: HTTP 407, proxy offers Basic, not
//! answered)".
//!
//! A request to one of Plumed's own names (`utils::server_address`) that
//! cannot connect (name resolution failed, connection refused or reset, TLS
//! failure) is tried once more at the server's fixed address, the name kept
//! for TLS; the way that worked goes first from then on.

use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
#[cfg(windows)]
use tokio::time::Instant;

/// Installs the process-wide rustls CryptoProvider, once. rustls 0.23 panics
/// on the first TLS connection without one, and every HTTPS client of the app
/// (this module, the PhoneMic relay client, the updater) shares it.
///
/// aws-lc-rs, not ring: with rustls' default `prefer-post-quantum` feature it
/// offers the hybrid X25519MLKEM768 key exchange first, so traffic recorded
/// today (relay rooms, update and model downloads) cannot be decrypted later
/// by a quantum computer breaking X25519 alone. ring has no ML-KEM. Servers
/// without ML-KEM still negotiate plain X25519.
///
/// Every client constructor calls it, so tests need no setup of their own.
/// Returns false when a provider was already installed (the usual case after
/// the first call).
pub fn install_tls_provider() -> bool {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_ok()
}

/// Most redirects a client follows.
const MAX_REDIRECTS: usize = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest wait for the next bytes of a streamed download.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// Which redirects a client follows.
#[derive(Clone, Copy)]
pub enum Redirects {
    /// None: a redirect is returned as the answer.
    None,
    /// Up to this many, anywhere.
    Limited(usize),
    /// Up to `MAX_REDIRECTS`, only to urls the function accepts (an answer
    /// redirecting elsewhere is returned as is).
    Allowed(fn(&reqwest::Url) -> bool),
}

#[derive(Debug, PartialEq)]
enum Decision {
    Follow,
    Stop,
    TooMany,
}

/// Whether to follow a redirect to `next` after `followed` redirects, the one
/// rule of both reqwest and the WinHTTP fallback.
fn redirect_decision(redirects: Redirects, followed: usize, next: &reqwest::Url) -> Decision {
    match redirects {
        Redirects::None => Decision::Stop,
        Redirects::Limited(max) if followed >= max => Decision::TooMany,
        Redirects::Limited(_) => Decision::Follow,
        Redirects::Allowed(_) if followed >= MAX_REDIRECTS => Decision::TooMany,
        Redirects::Allowed(allowed) => match allowed(next) {
            true => Decision::Follow,
            false => Decision::Stop,
        },
    }
}

/// The HTTP methods Plumed sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

impl Method {
    /// The method WinHTTP is given.
    #[cfg(windows)]
    fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Delete => "DELETE",
        }
    }

    fn reqwest(self) -> reqwest::Method {
        match self {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Delete => reqwest::Method::DELETE,
        }
    }
}

/// A client for one kind of request; see `client` and `streaming_client`.
#[derive(Clone)]
pub struct Client {
    reqwest: reqwest::Client,
    /// The same client resolving Plumed's names to `address_of`, built on
    /// first use.
    by_address: Arc<OnceLock<reqwest::Client>>,
    /// `server_address::of`, replaced by tests.
    address_of: fn(&str) -> Option<IpAddr>,
    user_agent: String,
    redirects: Redirects,
    https_only: bool,
    /// Whole request, body included (`None` for streamed downloads).
    total: Option<Duration>,
    connect: Duration,
    read: Duration,
}

/// A client for requests to `url`, each allowed `timeout` in all.
/// `max_redirects` is 0 for endpoints that must answer themselves (a redirect
/// is then the answer, not followed).
pub fn client(
    url: &str,
    timeout: Duration,
    user_agent: &str,
    max_redirects: usize,
) -> Result<Client, String> {
    let redirects = match max_redirects {
        0 => Redirects::None,
        n => Redirects::Limited(n),
    };
    Client::new(
        url,
        user_agent,
        redirects,
        Some(timeout),
        // Under the total, so a connection that hangs (a slow name
        // resolution included) is a connect error, retried at Plumed's
        // fixed address within the total.
        CONNECT_TIMEOUT.min(timeout / 2),
        timeout,
    )
}

/// A client for large downloads from `url`: no overall timeout, but one on
/// connecting and on each read. Redirects are followed only to urls
/// `redirect_allowed` accepts (none when it is `None`).
pub fn streaming_client(
    url: &str,
    user_agent: &str,
    redirect_allowed: Option<fn(&reqwest::Url) -> bool>,
) -> Result<Client, String> {
    let redirects = match redirect_allowed {
        None => Redirects::None,
        Some(allowed) => Redirects::Allowed(allowed),
    };
    Client::new(
        url,
        user_agent,
        redirects,
        None,
        CONNECT_TIMEOUT,
        READ_TIMEOUT,
    )
}

impl Client {
    fn new(
        url: &str,
        user_agent: &str,
        redirects: Redirects,
        total: Option<Duration>,
        connect: Duration,
        read: Duration,
    ) -> Result<Self, String> {
        install_tls_provider();
        let mut client = Self {
            reqwest: reqwest::Client::new(),
            by_address: Arc::new(OnceLock::new()),
            address_of: super::server_address::of,
            user_agent: user_agent.to_owned(),
            redirects,
            https_only: url.starts_with("https://"),
            total,
            connect,
            read,
        };
        client.reqwest = client.builder().build().map_err(|e| e.to_string())?;
        Ok(client)
    }

    /// The reqwest settings of this client.
    fn builder(&self) -> reqwest::ClientBuilder {
        let redirects = self.redirects;
        let policy = match redirects {
            Redirects::None => reqwest::redirect::Policy::none(),
            _ => reqwest::redirect::Policy::custom(move |attempt| {
                // `previous` starts with the first url, not a redirect.
                let followed = attempt.previous().len().saturating_sub(1);
                match redirect_decision(redirects, followed, attempt.url()) {
                    Decision::Follow => attempt.follow(),
                    Decision::Stop => attempt.stop(),
                    Decision::TooMany => attempt.error("too many redirects"),
                }
            }),
        };
        let builder = reqwest::Client::builder()
            .https_only(self.https_only)
            .redirect(policy)
            .user_agent(&self.user_agent)
            .connect_timeout(self.connect)
            .read_timeout(self.read);
        match self.total {
            Some(total) => builder.timeout(total),
            None => builder,
        }
    }

    /// The client reaching Plumed's names at their fixed address.
    fn by_address(&self) -> Result<reqwest::Client, String> {
        if let Some(client) = self.by_address.get() {
            return Ok(client.clone());
        }
        let resolver = super::server_address::Resolver {
            address_of: self.address_of,
        };
        let client = self
            .builder()
            .dns_resolver(Arc::new(resolver))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(self.by_address.get_or_init(|| client).clone())
    }

    /// GET `url` with extra `headers`, see `send`.
    pub async fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<Response, String> {
        self.send(Method::Get, url, headers, Vec::new()).await
    }

    /// Sends `method` to `url` with extra `headers` (the content type among
    /// them) and `body` (empty: none). The error says why without the url
    /// (see `error_cause`), plus what WinHTTP tried on Windows.
    pub async fn send(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Response, String> {
        #[cfg(windows)]
        return self.send_on_windows(method, url, headers, body).await;
        #[cfg(not(windows))]
        return self
            .send_with_reqwest(method, url, headers, body)
            .await
            .map_err(|failure| failure.cause);
    }

    /// Sends the request with reqwest, and for Plumed's names also at the
    /// server's fixed address when the first way could not connect.
    async fn send_with_reqwest(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Response, Failure> {
        let host = reqwest::Url::parse(url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        let Some(address) = host.as_deref().and_then(self.address_of) else {
            return self
                .send_with(&self.reqwest, method, url, headers, body)
                .await
                .map_err(Failure::from);
        };
        let by_address = self.by_address().map_err(|cause| Failure {
            cause,
            connect: false,
        })?;
        let address_first = PREFER_ADDRESS.load(Ordering::Relaxed);
        let (first, second) = match address_first {
            true => (&by_address, &self.reqwest),
            false => (&self.reqwest, &by_address),
        };
        let first_error = match self
            .send_with(first, method, url, headers, body.clone())
            .await
        {
            Ok(response) => return Ok(response),
            // Not connected: nothing reached the server, so even a POST can go again.
            Err(e) if e.is_connect() => e,
            Err(e) => return Err(Failure::from(e)),
        };
        match self.send_with(second, method, url, headers, body).await {
            Ok(response) => {
                let host = host.unwrap_or_default();
                if PREFER_ADDRESS.swap(!address_first, Ordering::Relaxed) == address_first {
                    match address_first {
                        false => log::info!("{host} reached at its fixed address {address} after {}, which goes first from now on", error_cause(first_error)),
                        true => log::info!("{host} reached through name resolution again, which goes first from now on"),
                    }
                }
                Ok(response)
            }
            Err(second_error) => {
                let connect = second_error.is_connect();
                let (by_name, at_address) = match address_first {
                    true => (second_error, first_error),
                    false => (first_error, second_error),
                };
                Err(Failure {
                    cause: format!(
                        "{} (at {address}: {})",
                        error_cause(by_name),
                        error_cause(at_address)
                    )
                    .replace("; ", ", "),
                    connect,
                })
            }
        }
    }

    async fn send_with(
        &self,
        client: &reqwest::Client,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Response, reqwest::Error> {
        let mut request = client.request(method.reqwest(), url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        if !body.is_empty() {
            request = request.body(body);
        }
        let response = request.send().await?;
        Ok(Response {
            status: response.status().as_u16(),
            body: Body::Reqwest(response),
        })
    }
}

/// An answer, from reqwest or WinHTTP.
pub struct Response {
    status: u16,
    body: Body,
}

enum Body {
    Reqwest(reqwest::Response),
    #[cfg(windows)]
    WinHttp {
        head: super::winhttp::Head,
        body: super::winhttp::Body,
        /// End of the client's overall timeout, if any.
        deadline: Option<Instant>,
    },
}

impl Response {
    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Whether WinHTTP brought this answer (Windows fallback).
    pub fn via_winhttp(&self) -> bool {
        match self.body {
            Body::Reqwest(_) => false,
            #[cfg(windows)]
            Body::WinHttp { .. } => true,
        }
    }

    /// The value of header `name` (any case), if it is text.
    pub fn header(&self, name: &str) -> Option<&str> {
        match &self.body {
            Body::Reqwest(response) => response.headers().get(name)?.to_str().ok(),
            #[cfg(windows)]
            Body::WinHttp { head, .. } => head.header(name),
        }
    }

    pub fn content_length(&self) -> Option<u64> {
        match &self.body {
            Body::Reqwest(response) => response.content_length(),
            #[cfg(windows)]
            Body::WinHttp { head, .. } => head.header("content-length")?.trim().parse().ok(),
        }
    }

    /// The next bytes of the body, `None` at the end.
    pub async fn chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        match &mut self.body {
            Body::Reqwest(response) => response
                .chunk()
                .await
                .map(|chunk| chunk.map(Vec::from))
                .map_err(error_cause),
            #[cfg(windows)]
            Body::WinHttp { body, deadline, .. } => match deadline {
                Some(deadline) => tokio::time::timeout_at(*deadline, body.chunk())
                    .await
                    .map_err(|_| "timeout".to_owned())?,
                None => body.chunk().await,
            },
        }
    }

    /// The whole body, refused past `max` bytes.
    pub async fn bytes(self, max: u64) -> Result<Vec<u8>, String> {
        self.bytes_up_to(max)
            .await?
            .ok_or_else(|| format!("answer larger than {max} bytes"))
    }

    /// The whole body, `None` past `max` bytes (reading stops there), for
    /// callers telling a too large answer from a network failure.
    pub async fn bytes_up_to(mut self, max: u64) -> Result<Option<Vec<u8>>, String> {
        let mut bytes = Vec::new();
        while let Some(chunk) = self.chunk().await? {
            if (bytes.len() + chunk.len()) as u64 > max {
                return Ok(None);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some(bytes))
    }
}

/// A request reqwest could not send.
struct Failure {
    /// See `error_cause`.
    cause: String,
    /// Whether it never connected, so nothing reached the server (read by the Windows fallback).
    #[cfg_attr(not(windows), allow(dead_code))]
    connect: bool,
}

impl From<reqwest::Error> for Failure {
    fn from(error: reqwest::Error) -> Self {
        Self {
            connect: error.is_connect(),
            cause: error_cause(error),
        }
    }
}

/// Set once the server's fixed address got through where name resolution
/// failed: it then goes first for Plumed's names (and unset the other way).
static PREFER_ADDRESS: AtomicBool = AtomicBool::new(false);

/// Whether Plumed's names are reached at the server's fixed address, for the
/// bug report.
pub fn server_address_in_use() -> bool {
    PREFER_ADDRESS.load(Ordering::Relaxed)
}

/// Why a request failed, for messages a user can send back: `timeout`, else
/// the chain of causes below reqwest's "error sending request for url (...)",
/// which says nothing by itself ("client error (Connect): tcp connect error:
/// Connection refused (os error 111)", "... tunnel error: proxy authorization
/// required"). A cause already quoted by the one above it is skipped. Never
/// the url: PhoneMic's hold the room id.
fn error_cause(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return "timeout".to_owned();
    }
    let error = error.without_url();
    let mut parts: Vec<String> = Vec::new();
    let mut cause = std::error::Error::source(&error);
    while let Some(current) = cause {
        let text = current.to_string();
        if !parts.last().is_some_and(|above| above.contains(&text)) {
            parts.push(text);
        }
        cause = current.source();
    }
    match parts.is_empty() {
        true => error.to_string(),
        false => parts.join(": "),
    }
}

/// Set once WinHTTP got an answer reqwest could not: it then goes first.
#[cfg(windows)]
static PREFER_WINHTTP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the WinHTTP fallback has been needed since the app started (always
/// false outside Windows), for the bug report.
pub fn winhttp_in_use() -> bool {
    #[cfg(windows)]
    return PREFER_WINHTTP.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(windows))]
    return false;
}

/// The two error messages of a failed request, one source's detail: never
/// "; ", which separates sources in the messages shown to the user.
#[cfg_attr(not(windows), allow(dead_code))]
fn both_failed(reqwest: &str, winhttp: &str) -> String {
    format!("{reqwest} (WinHTTP: {winhttp})").replace("; ", ", ")
}

#[cfg(windows)]
impl Client {
    async fn send_on_windows(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Response, String> {
        let resendable = method == Method::Get;
        if PREFER_WINHTTP.load(Ordering::Relaxed) {
            let winhttp = match self
                .send_with_winhttp(method, url, headers, body.clone())
                .await
            {
                Ok(response) => return Ok(response),
                Err(winhttp) => winhttp,
            };
            // A POST or DELETE may have reached the server: not sent twice.
            if !resendable {
                return Err(winhttp);
            }
            return self
                .send_with_reqwest(method, url, headers, body)
                .await
                .map_err(|reqwest| both_failed(&reqwest.cause, &winhttp));
        }
        let reqwest = match self
            .send_with_reqwest(method, url, headers, body.clone())
            .await
        {
            Ok(response) if response.status != 407 => return Ok(response),
            Ok(_) => "HTTP 407, proxy authorization required".to_owned(),
            // Not connected (the proxy's 407 on CONNECT included): nothing
            // reached the server, so even a POST can go again.
            Err(e) if resendable || e.connect => e.cause,
            Err(e) => return Err(e.cause),
        };
        match self.send_with_winhttp(method, url, headers, body).await {
            Ok(response) => {
                if response.status < 400 && !PREFER_WINHTTP.swap(true, Ordering::Relaxed) {
                    log::info!("WinHTTP got through where reqwest failed ({reqwest}), WinHTTP goes first from now on");
                }
                Ok(response)
            }
            Err(winhttp) => {
                let error = both_failed(&reqwest, &winhttp);
                log::warn!("reqwest and WinHTTP both failed: {error}");
                Err(error)
            }
        }
    }

    /// Sends the request through WinHTTP, following the redirects of a GET
    /// with `redirect_decision` (WinHTTP itself follows none; the clients
    /// sending POST or DELETE follow none either).
    async fn send_with_winhttp(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Response, String> {
        use super::winhttp;
        let deadline = self.total.map(|total| Instant::now() + total);
        let mut url = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
        let mut followed = 0;
        loop {
            if self.https_only && url.scheme() != "https" {
                return Err("refused a url that is not https".to_owned());
            }
            let request = winhttp::Request {
                method: method.name(),
                url: url.clone(),
                user_agent: self.user_agent.clone(),
                headers: headers
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), value.clone()))
                    .collect(),
                connect_timeout: self.connect,
                read_timeout: self.read,
                body: body.clone(),
            };
            let (head, answer) = match deadline {
                Some(deadline) => tokio::time::timeout_at(deadline, winhttp::send(request))
                    .await
                    .map_err(|_| "timeout".to_owned())??,
                None => winhttp::send(request).await?,
            };
            log::info!("WinHTTP: {}", head.trail);
            let next = match (method, head.status) {
                (Method::Get, 301 | 302 | 303 | 307 | 308) => {
                    head.header("location").map(|to| url.join(to))
                }
                _ => None,
            };
            if let Some(next) = next {
                let next = next.map_err(|e| format!("bad redirect: {e}"))?;
                match redirect_decision(self.redirects, followed, &next) {
                    Decision::Follow => {
                        followed += 1;
                        url = next;
                        continue;
                    }
                    Decision::TooMany => return Err("too many redirects".to_owned()),
                    Decision::Stop => {}
                }
            }
            return Ok(Response {
                status: head.status,
                body: Body::WinHttp {
                    head,
                    body: answer,
                    deadline,
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_provider_offers_post_quantum_key_exchange_first() {
        // Guards against a return to ring (no ML-KEM) or the loss of rustls'
        // `prefer-post-quantum` feature: the first group a ClientHello offers
        // must be the hybrid X25519MLKEM768.
        install_tls_provider();
        let provider = rustls::crypto::CryptoProvider::get_default().unwrap();
        assert_eq!(
            provider.kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
    }

    #[tokio::test]
    async fn a_refused_connection_says_so_instead_of_error_sending_request() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/rooms/R00M", listener.local_addr().unwrap());
        drop(listener);
        let Err(cause) = client(&url, Duration::from_secs(5), "test", 0)
            .unwrap()
            .get(&url, &[])
            .await
        else {
            panic!("connected to a closed port");
        };
        assert!(cause.to_lowercase().contains("refused"), "{cause}");
        assert!(!cause.contains("error sending request"), "{cause}");
        assert!(!cause.contains("R00M"), "{cause}");
    }

    /// Pretends "localhost" is a Plumed name served at 127.0.0.2, so the
    /// name (127.0.0.1) and the address are two different servers.
    #[cfg(not(target_os = "macos"))]
    fn localhost_at_127_0_0_2(host: &str) -> Option<IpAddr> {
        (host == "localhost").then_some(IpAddr::from([127, 0, 0, 2]))
    }

    /// A Plumed name that cannot connect is reached at the server's fixed
    /// address, still under its name, and the address then goes first.
    /// 127.0.0.2 is not a loopback address on macOS.
    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn a_plumed_name_that_cannot_connect_is_reached_at_its_fixed_address() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.2:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let mut hosts = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
                    let read = sock.read(&mut buf).await.unwrap();
                    assert!(read > 0, "connection closed early");
                    request.extend_from_slice(&buf[..read]);
                }
                sock.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                )
                .await
                .unwrap();
                let request = String::from_utf8(request).unwrap();
                hosts.extend(
                    request
                        .lines()
                        .filter_map(|l| l.strip_prefix("host: "))
                        .map(str::to_owned),
                );
            }
            hosts
        });
        // Nothing listens on 127.0.0.1 (nor ::1) at this port.
        let url = format!("http://localhost:{port}/healthz");
        let mut client = client(&url, Duration::from_secs(5), "test", 0).unwrap();
        client.address_of = localhost_at_127_0_0_2;
        for _ in 0..2 {
            let response = client.get(&url, &[]).await.unwrap();
            assert_eq!(response.status(), 200);
            assert!(server_address_in_use());
        }
        let host = format!("localhost:{port}");
        assert_eq!(server.await.unwrap(), [host.clone(), host]);
    }

    /// When neither the name nor the fixed address answers, the error gives
    /// both causes as one source.
    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn a_failure_at_both_the_name_and_the_address_gives_both_causes() {
        let listener = std::net::TcpListener::bind("127.0.0.2:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let url = format!("http://localhost:{port}/healthz");
        let mut client = client(&url, Duration::from_secs(5), "test", 0).unwrap();
        client.address_of = localhost_at_127_0_0_2;
        let Err(cause) = client.get(&url, &[]).await else {
            panic!("connected to a closed port");
        };
        assert!(cause.contains("(at 127.0.0.2: "), "{cause}");
        assert!(cause.to_lowercase().contains("refused"), "{cause}");
        assert!(!cause.contains("; "), "{cause}");
    }

    /// A POST carries its method, headers and body, and the answer comes back.
    #[tokio::test]
    async fn sends_a_post_with_its_body() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api/send", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !String::from_utf8_lossy(&request).ends_with("{\"a\":1}") {
                let read = sock.read(&mut buf).await.unwrap();
                assert!(read > 0, "connection closed early");
                request.extend_from_slice(&buf[..read]);
            }
            sock.write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\nok")
                .await
                .unwrap();
            String::from_utf8(request).unwrap()
        });
        let headers = [("content-type", "application/json".to_owned())];
        let response = client(&url, Duration::from_secs(5), "test", 0)
            .unwrap()
            .send(Method::Post, &url, &headers, b"{\"a\":1}".to_vec())
            .await
            .unwrap();
        assert_eq!(response.status(), 201);
        assert_eq!(response.bytes(10).await.unwrap(), b"ok");
        let request = server.await.unwrap().to_lowercase();
        assert!(request.starts_with("post /api/send http/1.1"), "{request}");
        assert!(
            request.contains("content-type: application/json"),
            "{request}"
        );
        assert!(request.contains("content-length: 7"), "{request}");
        assert!(request.contains("user-agent: test"), "{request}");
    }

    #[test]
    fn one_redirect_rule() {
        let url = reqwest::Url::parse("https://cdn.example/file").unwrap();
        let only_example: fn(&reqwest::Url) -> bool = |url| url.host_str() == Some("cdn.example");
        let elsewhere: fn(&reqwest::Url) -> bool = |_| false;
        assert_eq!(redirect_decision(Redirects::None, 0, &url), Decision::Stop);
        assert_eq!(
            redirect_decision(Redirects::Limited(5), 4, &url),
            Decision::Follow
        );
        assert_eq!(
            redirect_decision(Redirects::Limited(5), 5, &url),
            Decision::TooMany
        );
        assert_eq!(
            redirect_decision(Redirects::Allowed(only_example), 0, &url),
            Decision::Follow
        );
        assert_eq!(
            redirect_decision(Redirects::Allowed(elsewhere), 0, &url),
            Decision::Stop
        );
        assert_eq!(
            redirect_decision(Redirects::Allowed(only_example), MAX_REDIRECTS, &url),
            Decision::TooMany
        );
    }

    #[test]
    fn a_failure_of_both_stacks_stays_one_source() {
        assert_eq!(
            both_failed(
                "tunnel error: proxy authorization required",
                "HTTP 407; proxy offers Basic, not answered"
            ),
            "tunnel error: proxy authorization required (WinHTTP: HTTP 407, proxy offers Basic, not answered)"
        );
    }
}
