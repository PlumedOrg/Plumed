//! The HTTP client of the Plumed fork's outgoing requests (medical data
//! updates, speech model downloads, app update listing, bug report connection
//! tests): HTTPS only for HTTPS urls, no cookie store, a fixed user agent.
//! Written with Claude Code.
//!
//! On Windows, a request reqwest cannot get through (any connection error, or
//! a proxy answering 407 because it wants a Windows login, which reqwest
//! cannot give) is sent again once through Windows' own HTTP stack
//! (`utils::winhttp`), with the same redirect rule, and WinHTTP goes first
//! from then on. When both fail the error keeps reqwest's cause and adds what
//! WinHTTP tried: "client error (Connect): tunnel error: proxy authorization
//! required (WinHTTP: HTTP 407, proxy offers Basic, not answered)".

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

/// A client for one kind of request; see `client` and `streaming_client`.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Client {
    reqwest: reqwest::Client,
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
        CONNECT_TIMEOUT.min(timeout),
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
        let https_only = url.starts_with("https://");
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
        install_tls_provider();
        let mut builder = reqwest::Client::builder()
            .https_only(https_only)
            .redirect(policy)
            .user_agent(user_agent)
            .connect_timeout(connect)
            .read_timeout(read);
        if let Some(total) = total {
            builder = builder.timeout(total);
        }
        Ok(Self {
            reqwest: builder.build().map_err(|e| e.to_string())?,
            user_agent: user_agent.to_owned(),
            redirects,
            https_only,
            total,
            connect,
            read,
        })
    }

    /// The reqwest client alone, without the WinHTTP fallback (usage
    /// statistics: not worth a second stack).
    pub fn reqwest_only(&self) -> &reqwest::Client {
        &self.reqwest
    }

    /// GET `url` with extra `headers`. The error says why (see
    /// `error_cause`), plus what WinHTTP tried on Windows.
    pub async fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<Response, String> {
        #[cfg(windows)]
        return self.get_on_windows(url, headers).await;
        #[cfg(not(windows))]
        return self.get_with_reqwest(url, headers).await;
    }

    async fn get_with_reqwest(
        &self,
        url: &str,
        headers: &[(&str, String)],
    ) -> Result<Response, String> {
        let mut request = self.reqwest.get(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let response = request.send().await.map_err(|e| error_cause(&e))?;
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
                .map_err(|e| error_cause(&e)),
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
    pub async fn bytes(mut self, max: u64) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        while let Some(chunk) = self.chunk().await? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() as u64 > max {
                return Err(format!("answer larger than {max} bytes"));
            }
        }
        Ok(bytes)
    }
}

/// Why a request failed, for messages a user can send back: `timeout`, else
/// the chain of causes below reqwest's "error sending request for url (...)",
/// which says nothing by itself ("client error (Connect): tcp connect error:
/// Connection refused (os error 111)", "... tunnel error: proxy authorization
/// required"). A cause already quoted by the one above it is skipped.
pub fn error_cause(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return "timeout".to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut cause = std::error::Error::source(error);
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
    async fn get_on_windows(
        &self,
        url: &str,
        headers: &[(&str, String)],
    ) -> Result<Response, String> {
        use std::sync::atomic::Ordering;
        if PREFER_WINHTTP.load(Ordering::Relaxed) {
            let winhttp = match self.get_with_winhttp(url, headers).await {
                Ok(response) => return Ok(response),
                Err(winhttp) => winhttp,
            };
            return self
                .get_with_reqwest(url, headers)
                .await
                .map_err(|reqwest| both_failed(&reqwest, &winhttp));
        }
        let reqwest = match self.get_with_reqwest(url, headers).await {
            Ok(response) if response.status != 407 => return Ok(response),
            Ok(_) => "HTTP 407, proxy authorization required".to_owned(),
            Err(reqwest) => reqwest,
        };
        match self.get_with_winhttp(url, headers).await {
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

    /// GET `url` through WinHTTP, following redirects with `redirect_decision`
    /// (WinHTTP itself follows none).
    async fn get_with_winhttp(
        &self,
        url: &str,
        headers: &[(&str, String)],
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
                url: url.clone(),
                user_agent: self.user_agent.clone(),
                headers: headers
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), value.clone()))
                    .collect(),
                connect_timeout: self.connect,
                read_timeout: self.read,
            };
            let (head, body) = match deadline {
                Some(deadline) => tokio::time::timeout_at(deadline, winhttp::get(request))
                    .await
                    .map_err(|_| "timeout".to_owned())??,
                None => winhttp::get(request).await?,
            };
            log::info!("WinHTTP: {}", head.trail);
            let next = match head.status {
                301 | 302 | 303 | 307 | 308 => head.header("location").map(|to| url.join(to)),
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
                    body,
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
        let url = format!("http://{}/", listener.local_addr().unwrap());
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
