//! The parts of the WinHTTP fallback that need no Windows API, so they are
//! tested on every OS: names for error codes and authentication schemes, the
//! scheme Plumed answers a proxy with, response header parsing and the
//! redaction of the proxy diagnostics (counts and kinds, never a host name).

/// `WINHTTP_AUTH_SCHEME_*` bits, as `WinHttpQueryAuthSchemes` reports them.
pub const SCHEME_BASIC: u32 = 1;
pub const SCHEME_NTLM: u32 = 2;
pub const SCHEME_PASSPORT: u32 = 4;
pub const SCHEME_DIGEST: u32 = 8;
pub const SCHEME_NEGOTIATE: u32 = 16;

const SCHEMES: [(u32, &str); 5] = [
    (SCHEME_NEGOTIATE, "Negotiate"),
    (SCHEME_NTLM, "NTLM"),
    (SCHEME_BASIC, "Basic"),
    (SCHEME_DIGEST, "Digest"),
    (SCHEME_PASSPORT, "Passport"),
];

/// "Negotiate NTLM" for the bits 16 | 2, "none" for 0.
pub fn scheme_names(schemes: u32) -> String {
    let names: Vec<&str> = SCHEMES
        .iter()
        .filter(|(bit, _)| schemes & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    match names.is_empty() {
        true => "none".to_owned(),
        false => names.join(" "),
    }
}

/// The scheme Plumed answers a proxy's 407 with: Negotiate (Kerberos), else
/// NTLM, both of which log in with the Windows session without any password
/// going over the network. Basic and Digest would need a password typed in,
/// so a proxy offering only those is not answered.
pub fn proxy_scheme(supported: u32) -> Option<u32> {
    [SCHEME_NEGOTIATE, SCHEME_NTLM]
        .into_iter()
        .find(|scheme| supported & scheme != 0)
}

/// "CANNOT_CONNECT (12029)" for a WinHTTP error code, "error 5" for others.
pub fn error_name(code: u32) -> String {
    let name = match code {
        12001 => "OUT_OF_HANDLES",
        12002 => "TIMEOUT",
        12004 => "INTERNAL_ERROR",
        12005 => "INVALID_URL",
        12006 => "UNRECOGNIZED_SCHEME",
        12007 => "NAME_NOT_RESOLVED",
        12009 => "INVALID_OPTION",
        12011 => "OPTION_NOT_SETTABLE",
        12015 => "LOGIN_FAILURE",
        12017 => "OPERATION_CANCELLED",
        12018 => "INCORRECT_HANDLE_TYPE",
        12019 => "INCORRECT_HANDLE_STATE",
        12029 => "CANNOT_CONNECT",
        12030 => "CONNECTION_ERROR",
        12032 => "RESEND_REQUEST",
        12037 => "SECURE_CERT_DATE_INVALID",
        12038 => "SECURE_CERT_CN_INVALID",
        12044 => "CLIENT_AUTH_CERT_NEEDED",
        12045 => "SECURE_INVALID_CA",
        12057 => "SECURE_CERT_REV_FAILED",
        12150 => "HEADER_NOT_FOUND",
        12152 => "INVALID_SERVER_RESPONSE",
        12156 => "REDIRECT_FAILED",
        12157 => "SECURE_CHANNEL_ERROR",
        12166 => "BAD_AUTO_PROXY_SCRIPT",
        12167 => "UNABLE_TO_DOWNLOAD_SCRIPT",
        12169 => "SECURE_INVALID_CERT",
        12170 => "SECURE_CERT_REVOKED",
        12175 => "SECURE_FAILURE",
        12176 => "UNHANDLED_SCRIPT_TYPE",
        12177 => "SCRIPT_EXECUTION_ERROR",
        12178 => "AUTO_PROXY_SERVICE_ERROR",
        12179 => "SECURE_CERT_WRONG_USAGE",
        12180 => "AUTODETECTION_FAILED",
        12181 => "HEADER_COUNT_EXCEEDED",
        12182 => "HEADER_SIZE_OVERFLOW",
        _ => return format!("error {code}"),
    };
    format!("{name} ({code})")
}

/// Name of a `WINHTTP_ACCESS_TYPE_*` value.
pub fn access_type_name(access_type: u32) -> &'static str {
    match access_type {
        0 => "default",
        1 => "direct",
        3 => "named proxy",
        4 => "automatic",
        _ => "unknown",
    }
}

/// The headers of a `WINHTTP_QUERY_RAW_HEADERS_CRLF` answer ("HTTP/1.1 200
/// OK\r\nContent-Length: 5\r\n\r\n"), names in lower case.
pub fn parse_raw_headers(raw: &str) -> Vec<(String, String)> {
    raw.split("\r\n")
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect()
}

/// The value of header `name` (any case) in `parse_raw_headers`'s output.
pub fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// What happened during a WinHTTP request, step by step, for logs and error
/// messages: "HTTP 407, proxy offers Negotiate NTLM, answered Negotiate
/// (autologon proxy-only), HTTP 200". Never holds a host name or a header.
#[derive(Debug, Default, Clone)]
pub struct Trail(Vec<String>);

impl Trail {
    pub fn push(&mut self, step: impl Into<String>) {
        self.0.push(step.into());
    }

    /// Whether the proxy asked Plumed to log in.
    pub fn answered_proxy(&self) -> bool {
        self.0.iter().any(|step| step.starts_with("HTTP 407"))
    }
}

impl std::fmt::Display for Trail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.join(", "))
    }
}

/// The kind of a proxy auto-configuration (PAC) url, never the url itself:
/// "none", "https", "http", "file" or "other".
pub fn url_kind(url: Option<&str>) -> &'static str {
    let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) else {
        return "none";
    };
    let lower = url.to_ascii_lowercase();
    match ["https://", "http://", "file:"]
        .into_iter()
        .find(|prefix| lower.starts_with(prefix))
    {
        Some("https://") => "https",
        Some("http://") => "http",
        Some(_) => "file",
        None => "other",
    }
}

fn entries(list: Option<&str>) -> Vec<&str> {
    list.unwrap_or_default()
        .split(|c: char| c == ';' || c.is_whitespace())
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// How many entries a proxy or bypass list has ("none", "1 entry", "3
/// entries"), never the entries themselves.
pub fn list_summary(list: Option<&str>) -> String {
    match entries(list).len() {
        0 => "none".to_owned(),
        1 => "1 entry".to_owned(),
        n => format!("{n} entries"),
    }
}

/// Whether a bypass list holds `<local>` (hosts without a dot go direct).
pub fn bypasses_local(list: Option<&str>) -> bool {
    entries(list)
        .iter()
        .any(|entry| entry.eq_ignore_ascii_case("<local>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_schemes_in_preference_order() {
        assert_eq!(
            scheme_names(SCHEME_NTLM | SCHEME_NEGOTIATE),
            "Negotiate NTLM"
        );
        assert_eq!(scheme_names(SCHEME_BASIC), "Basic");
        assert_eq!(scheme_names(0), "none");
    }

    #[test]
    fn answers_only_negotiate_or_ntlm() {
        let all = SCHEME_BASIC | SCHEME_NTLM | SCHEME_DIGEST | SCHEME_NEGOTIATE;
        assert_eq!(proxy_scheme(all), Some(SCHEME_NEGOTIATE));
        assert_eq!(proxy_scheme(SCHEME_NTLM | SCHEME_BASIC), Some(SCHEME_NTLM));
        assert_eq!(proxy_scheme(SCHEME_BASIC | SCHEME_DIGEST), None);
        assert_eq!(proxy_scheme(0), None);
    }

    #[test]
    fn names_errors() {
        assert_eq!(error_name(12029), "CANNOT_CONNECT (12029)");
        assert_eq!(error_name(12180), "AUTODETECTION_FAILED (12180)");
        assert_eq!(error_name(5), "error 5");
    }

    #[test]
    fn parses_raw_headers() {
        let headers = parse_raw_headers(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 10-19/20\r\nLocation: https://a/b?c=d:e\r\n\r\n",
        );
        assert_eq!(header(&headers, "content-range"), Some("bytes 10-19/20"));
        assert_eq!(header(&headers, "Location"), Some("https://a/b?c=d:e"));
        assert_eq!(header(&headers, "content-length"), None);
    }

    #[test]
    fn trail_reads_as_steps() {
        let mut trail = Trail::default();
        assert!(!trail.answered_proxy());
        trail.push("HTTP 407, proxy offers NTLM");
        trail.push("HTTP 200");
        assert_eq!(trail.to_string(), "HTTP 407, proxy offers NTLM, HTTP 200");
        assert!(trail.answered_proxy());
    }

    #[test]
    fn diagnostics_never_show_hosts() {
        assert_eq!(url_kind(Some("http://wpad.corp.example/proxy.pac")), "http");
        assert_eq!(url_kind(Some("HTTPS://x/p.pac")), "https");
        assert_eq!(url_kind(Some("file://C:/p.pac")), "file");
        assert_eq!(url_kind(Some("  ")), "none");
        assert_eq!(url_kind(None), "none");
        assert_eq!(url_kind(Some("proxy.pac")), "other");
        assert_eq!(list_summary(Some("proxy.corp:8080")), "1 entry");
        assert_eq!(list_summary(Some("http=a:80;https=b:443 c:1")), "3 entries");
        assert_eq!(list_summary(Some(";")), "none");
        assert!(bypasses_local(Some("*.corp;<LOCAL>")));
        assert!(!bypasses_local(Some("*.corp")));
        assert_eq!(access_type_name(4), "automatic");
    }
}
