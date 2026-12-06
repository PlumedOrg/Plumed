//! Windows' own HTTP stack (WinHTTP) as a fallback for networks where reqwest
//! fails: a proxy chosen by a PAC file or WPAD (reqwest only reads the
//! registry's fixed proxy), or a proxy asking for a Windows login (NTLM or
//! Kerberos, which reqwest cannot do: "tunnel error: proxy authorization
//! required"). Plumed fork, written with Claude Code.
//!
//! Deliberately plain, so the app does nothing a network administrator would
//! find odd: the session uses the system's automatic proxy settings
//! (`WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY`, like Windows' own components), the
//! certificate checks stay Windows' defaults, cookies are off and WinHTTP
//! follows no redirect itself (the caller decides with the same rule as
//! reqwest). The Windows login is only offered to a proxy that asked for it
//! (407) with Negotiate or NTLM, never a typed password, never Basic or
//! Digest, never a server (a 401 is returned as is), with the autologon
//! policy limited to proxies when this Windows version knows that level.

use super::helpers::{access_type_name, bypasses_local, list_summary, url_kind};
use super::helpers::{error_name, header, parse_raw_headers, proxy_scheme, scheme_names, Trail};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use windows_sys::Win32::Foundation::{GetLastError, GlobalFree, ERROR_INSUFFICIENT_BUFFER};
use windows_sys::Win32::Networking::WinHttp::*;

/// Times WinHTTP may ask to send the same request again
/// (`ERROR_WINHTTP_RESEND_REQUEST`, for example after a proxy closed the
/// connection during the login).
const MAX_RESENDS: u32 = 3;
const READ_SIZE: usize = 64 * 1024;

/// One request.
pub struct Request {
    /// "GET", "POST" or "DELETE".
    pub method: &'static str,
    pub url: reqwest::Url,
    pub user_agent: String,
    pub headers: Vec<(String, String)>,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
    /// Sent as is (empty: no body). Kept for the resends and the login.
    pub body: Vec<u8>,
}

/// The status line and headers of an answer, plus what happened on the way.
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub trail: Trail,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

/// The body of an answer, read by a WinHTTP thread.
pub struct Body {
    chunks: mpsc::Receiver<Result<Vec<u8>, String>>,
}

impl Body {
    /// The next bytes, `None` at the end. Dropping the body stops the thread.
    pub async fn chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        self.chunks.recv().await.transpose()
    }
}

/// Sends `request` on a thread of its own (WinHTTP's synchronous mode blocks)
/// and returns once the headers are in. The error is the trail of what was
/// tried, ending with what failed.
pub async fn send(request: Request) -> Result<(Head, Body), String> {
    let (head_sender, head) = oneshot::channel();
    let (chunk_sender, chunks) = mpsc::channel(4);
    std::thread::Builder::new()
        .name("winhttp".to_owned())
        .spawn(move || run(&request, head_sender, chunk_sender))
        .map_err(|e| format!("could not start the WinHTTP thread: {e}"))?;
    let head = head
        .await
        .map_err(|_| "the WinHTTP thread stopped".to_owned())??;
    Ok((head, Body { chunks }))
}

/// A WinHTTP handle, closed when dropped.
struct Handle(*mut c_void);

// SAFETY: WinHTTP handles may be used from any thread; each one is only used
// by the thread that owns it.
unsafe impl Send for Handle {}

impl Handle {
    fn open(raw: *mut c_void, what: &str) -> Result<Self, String> {
        match raw.is_null() {
            true => Err(format!("{what} failed: {}", last_error())),
            false => Ok(Self(raw)),
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP and is closed only here.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// The handles of one request, the request first so it is closed first.
struct Open {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

fn last_error() -> String {
    // SAFETY: no precondition.
    error_name(unsafe { GetLastError() })
}

/// `text` as a NUL-terminated UTF-16 string.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn millis(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}

/// WinHTTP takes the body length as a u32 (bodies here are a few KiB).
fn body_size(body: &[u8]) -> Result<u32, String> {
    u32::try_from(body.len()).map_err(|_| "request body too large".to_owned())
}

fn set_option(handle: &Handle, option: u32, value: u32) -> bool {
    // SAFETY: `value` outlives the call, its size is given.
    unsafe {
        WinHttpSetOption(
            handle.0,
            option,
            (&value as *const u32).cast(),
            size_of::<u32>() as u32,
        ) != 0
    }
}

fn run(
    request: &Request,
    head_sender: oneshot::Sender<Result<Head, String>>,
    chunk_sender: mpsc::Sender<Result<Vec<u8>, String>>,
) {
    let mut trail = Trail::default();
    let exchanged = open(request).and_then(|open| {
        let status = exchange(&open, request, &mut trail)?;
        Ok((open, status))
    });
    let (open, status) = match exchanged {
        Ok(done) => done,
        Err(step) => {
            trail.push(step);
            let _ = head_sender.send(Err(trail.to_string()));
            return;
        }
    };
    trail.push(format!("HTTP {status}"));
    let headers = raw_headers(&open.request)
        .map(|raw| parse_raw_headers(&raw))
        .unwrap_or_default();
    let head = Head {
        status,
        headers,
        trail,
    };
    if head_sender.send(Ok(head)).is_err() {
        return;
    }
    let mut buffer = vec![0u8; READ_SIZE];
    loop {
        let mut read = 0u32;
        // SAFETY: the buffer holds `READ_SIZE` bytes and outlives the call.
        let ok = unsafe {
            WinHttpReadData(
                open.request.0,
                buffer.as_mut_ptr().cast(),
                READ_SIZE as u32,
                &mut read,
            )
        } != 0;
        let chunk = match (ok, read) {
            (false, _) => Err(format!("WinHTTP read failed: {}", last_error())),
            (true, 0) => return,
            (true, n) => Ok(buffer[..n as usize].to_vec()),
        };
        let failed = chunk.is_err();
        if chunk_sender.blocking_send(chunk).is_err() || failed {
            return;
        }
    }
}

fn open(request: &Request) -> Result<Open, String> {
    let url = &request.url;
    let host = url.host_str().ok_or("the url has no host")?;
    let port = url.port_or_known_default().unwrap_or(0);
    let mut object = url.path().to_owned();
    if let Some(query) = url.query() {
        object.push('?');
        object.push_str(query);
    }
    let flags = match url.scheme() {
        "https" => WINHTTP_FLAG_SECURE,
        _ => 0,
    };
    let agent = wide(&request.user_agent);
    // SAFETY: every string is NUL-terminated and outlives its call; null
    // pointers are the documented defaults.
    unsafe {
        let session = Handle::open(
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        let connection = Handle::open(
            WinHttpConnect(session.0, wide(host).as_ptr(), port, 0),
            "WinHttpConnect",
        )?;
        let request_handle = Handle::open(
            WinHttpOpenRequest(
                connection.0,
                wide(request.method).as_ptr(),
                wide(&object).as_ptr(),
                null(),
                null(),
                null(),
                flags,
            ),
            "WinHttpOpenRequest",
        )?;
        let connect = millis(request.connect_timeout);
        let read = millis(request.read_timeout);
        if WinHttpSetTimeouts(request_handle.0, connect, connect, read, read) == 0 {
            return Err(format!("WinHttpSetTimeouts failed: {}", last_error()));
        }
        let settings = [
            (
                WINHTTP_OPTION_REDIRECT_POLICY,
                WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
            ),
            (
                WINHTTP_OPTION_AUTOLOGON_POLICY,
                WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
            ),
            (WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES),
        ];
        for (option, value) in settings {
            if !set_option(&request_handle, option, value) {
                return Err(format!(
                    "WinHttpSetOption {option} failed: {}",
                    last_error()
                ));
            }
        }
        Ok(Open {
            request: request_handle,
            _connection: connection,
            _session: session,
        })
    }
}

/// Sends the request until it gets an answer other than a first 407, which it
/// answers with the Windows login. Returns the status.
fn exchange(open: &Open, request: &Request, trail: &mut Trail) -> Result<u16, String> {
    let headers: String = request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let headers = wide(&headers);
    let (headers_ptr, headers_len) = match request.headers.is_empty() {
        true => (null(), 0),
        false => (headers.as_ptr(), u32::MAX),
    };
    let (body_ptr, body_len) = match request.body.is_empty() {
        true => (null(), 0),
        false => (
            request.body.as_ptr().cast::<c_void>(),
            body_size(&request.body)?,
        ),
    };
    let mut resends = 0;
    let mut answered = false;
    loop {
        // SAFETY: the headers are NUL-terminated (length -1) and the body is
        // `body_len` bytes; both outlive the calls.
        let sent = unsafe {
            WinHttpSendRequest(
                open.request.0,
                headers_ptr,
                headers_len,
                body_ptr,
                body_len,
                body_len,
                0,
            ) != 0
                && WinHttpReceiveResponse(open.request.0, null_mut()) != 0
        };
        if !sent {
            // SAFETY: no precondition.
            let code = unsafe { GetLastError() };
            if code == ERROR_WINHTTP_RESEND_REQUEST && resends < MAX_RESENDS {
                resends += 1;
                trail.push("WinHTTP asked to resend");
                continue;
            }
            return Err(format!("sending failed: {}", error_name(code)));
        }
        let status = status_code(&open.request)?;
        match (status, answered) {
            (407, false) => {
                answer_proxy(&open.request, trail)?;
                answered = true;
            }
            (407, true) => {
                return Err("HTTP 407 again: the proxy refused the Windows login".to_owned())
            }
            _ => return Ok(status),
        }
    }
}

/// Offers the Windows login to the proxy that answered 407, if it accepts
/// Negotiate or NTLM.
fn answer_proxy(request: &Handle, trail: &mut Trail) -> Result<(), String> {
    let (mut supported, mut first, mut target) = (0u32, 0u32, 0u32);
    // SAFETY: plain out parameters.
    if unsafe { WinHttpQueryAuthSchemes(request.0, &mut supported, &mut first, &mut target) } == 0 {
        return Err(format!(
            "HTTP 407, WinHttpQueryAuthSchemes failed: {}",
            last_error()
        ));
    }
    trail.push(format!(
        "HTTP 407, proxy offers {}",
        scheme_names(supported)
    ));
    if target != WINHTTP_AUTH_TARGET_PROXY {
        return Err("the login is asked for by a server, not answered".to_owned());
    }
    let scheme = proxy_scheme(supported)
        .ok_or("neither Negotiate nor NTLM offered (a password would be needed), not answered")?;
    // Only proxies get the login automatically; older Windows versions lack
    // that level, then LOW lets WinHTTP use it for the proxy we answer here
    // (a server's 401 is never answered).
    let level = match set_option(
        request,
        WINHTTP_OPTION_AUTOLOGON_POLICY,
        WINHTTP_AUTOLOGON_SECURITY_LEVEL_PROXY_ONLY,
    ) {
        true => "proxy-only",
        false
            if set_option(
                request,
                WINHTTP_OPTION_AUTOLOGON_POLICY,
                WINHTTP_AUTOLOGON_SECURITY_LEVEL_LOW,
            ) =>
        {
            "low"
        }
        false => {
            return Err(format!(
                "setting the autologon policy failed: {}",
                last_error()
            ))
        }
    };
    // SAFETY: null user name and password mean the logged in user's own
    // credentials, which never leave the Negotiate or NTLM exchange.
    if unsafe {
        WinHttpSetCredentials(
            request.0,
            WINHTTP_AUTH_TARGET_PROXY,
            scheme,
            null(),
            null(),
            null_mut(),
        )
    } == 0
    {
        return Err(format!("WinHttpSetCredentials failed: {}", last_error()));
    }
    trail.push(format!(
        "answered {} (autologon {level})",
        scheme_names(scheme)
    ));
    Ok(())
}

fn status_code(request: &Handle) -> Result<u16, String> {
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `status` holds `size` bytes.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        )
    } != 0;
    match ok {
        true => u16::try_from(status).map_err(|_| format!("odd status {status}")),
        false => Err(format!("reading the status failed: {}", last_error())),
    }
}

fn raw_headers(request: &Handle) -> Option<String> {
    let mut size = 0u32;
    // SAFETY: a null buffer asks for the size.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            null_mut(),
            &mut size,
            null_mut(),
        );
        if GetLastError() != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: the buffer holds `size` bytes.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            buffer.as_mut_ptr().cast(),
            &mut size,
            null_mut(),
        )
    } != 0;
    ok.then(|| String::from_utf16_lossy(&buffer[..size as usize / 2]))
}

/// A string WinHTTP allocated: read, then freed.
fn take_string(text: *mut u16) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: WinHTTP returns NUL-terminated strings allocated with
    // GlobalAlloc, freed here once.
    unsafe {
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        GlobalFree(text.cast());
        Some(value)
    }
}

/// The system proxy settings, without any host name (counts and kinds only,
/// see `helpers`), and what the automatic configuration picks for `url`. For
/// the bug report: may take a few seconds (WPAD), run it off the async
/// runtime. Auto-detection and the PAC file are only used when Windows itself
/// is set to use them, and nothing logs in to download the PAC file.
pub fn diagnostics(url: &str) -> Vec<(String, String)> {
    let mut lines: Vec<(String, String)> = Vec::new();
    let mut line = |key: &str, value: String| lines.push((key.to_owned(), value));

    let mut ie = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG {
        fAutoDetect: 0,
        lpszAutoConfigUrl: null_mut(),
        lpszProxy: null_mut(),
        lpszProxyBypass: null_mut(),
    };
    // SAFETY: plain out parameter, its strings freed by `take_string`.
    let (auto_detect, pac) = match unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut ie) } != 0 {
        true => {
            let pac = take_string(ie.lpszAutoConfigUrl);
            let proxy = take_string(ie.lpszProxy);
            let bypass = take_string(ie.lpszProxyBypass);
            line("system_auto_detect", (ie.fAutoDetect != 0).to_string());
            line("system_pac_url", url_kind(pac.as_deref()).to_owned());
            line("system_proxy", list_summary(proxy.as_deref()));
            line("system_bypass", list_summary(bypass.as_deref()));
            line(
                "system_bypass_local",
                bypasses_local(bypass.as_deref()).to_string(),
            );
            (ie.fAutoDetect != 0, pac)
        }
        false => {
            line("system_settings", format!("unreadable: {}", last_error()));
            (false, None)
        }
    };

    let mut default = WINHTTP_PROXY_INFO {
        dwAccessType: 0,
        lpszProxy: null_mut(),
        lpszProxyBypass: null_mut(),
    };
    // SAFETY: plain out parameter, its strings freed by `take_string`.
    match unsafe { WinHttpGetDefaultProxyConfiguration(&mut default) } != 0 {
        true => {
            let proxy = take_string(default.lpszProxy);
            take_string(default.lpszProxyBypass);
            line(
                "winhttp_default",
                format!(
                    "{}, proxy {}",
                    access_type_name(default.dwAccessType),
                    list_summary(proxy.as_deref())
                ),
            );
        }
        false => line("winhttp_default", format!("unreadable: {}", last_error())),
    }

    line(
        "automatic_proxy_for_github",
        proxy_for_url(url, auto_detect, pac.as_deref()),
    );
    lines
}

/// What WPAD or the PAC file picks for `url`: "direct", "2 proxies"...
fn proxy_for_url(url: &str, auto_detect: bool, pac: Option<&str>) -> String {
    let pac = pac.filter(|pac| !pac.trim().is_empty());
    if !auto_detect && pac.is_none() {
        return "no automatic configuration".to_owned();
    }
    let pac_wide = pac.map(wide);
    let mut flags = 0;
    if auto_detect {
        flags |= WINHTTP_AUTOPROXY_AUTO_DETECT;
    }
    if pac_wide.is_some() {
        flags |= WINHTTP_AUTOPROXY_CONFIG_URL;
    }
    let mut options = WINHTTP_AUTOPROXY_OPTIONS {
        dwFlags: flags,
        dwAutoDetectFlags: match auto_detect {
            true => WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A,
            false => 0,
        },
        lpszAutoConfigUrl: pac_wide.as_ref().map_or(null(), |pac| pac.as_ptr()),
        lpvReserved: null_mut(),
        dwReserved: 0,
        fAutoLogonIfChallenged: 0,
    };
    let mut info = WINHTTP_PROXY_INFO {
        dwAccessType: 0,
        lpszProxy: null_mut(),
        lpszProxyBypass: null_mut(),
    };
    let agent = wide("Plumed");
    // SAFETY: strings NUL-terminated and alive during the calls, out
    // parameter strings freed by `take_string`.
    unsafe {
        let session = match Handle::open(
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                null(),
                null(),
                0,
            ),
            "WinHttpOpen",
        ) {
            Ok(session) => session,
            Err(e) => return e,
        };
        if WinHttpGetProxyForUrl(session.0, wide(url).as_ptr(), &mut options, &mut info) == 0 {
            return format!("failed: {}", last_error());
        }
    }
    let proxy = take_string(info.lpszProxy);
    take_string(info.lpszProxyBypass);
    match info.dwAccessType {
        WINHTTP_ACCESS_TYPE_NAMED_PROXY => format!("proxy, {}", list_summary(proxy.as_deref())),
        WINHTTP_ACCESS_TYPE_NO_PROXY => "direct".to_owned(),
        other => access_type_name(other).to_owned(),
    }
}
