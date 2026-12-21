//! The fixed address of Plumed's server, a second way to reach it when the
//! system's name resolution fails (a DNS server down, slow or answering
//! wrongly). Every `plumed.fr` and `olicorne.org` name (relays, statistics)
//! is served by the same machine, so `utils::http` retries a request that
//! could not connect at this address, keeping the name for TLS: the
//! certificate is still checked against `turn.plumed.fr`, never the address.
//! Written with Claude Code.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// The machine behind every Plumed name.
const PLUMED_SERVER: IpAddr = IpAddr::V4(Ipv4Addr::new(37, 59, 96, 139));

/// Domains served by `PLUMED_SERVER`, with all their subdomains.
const PLUMED_DOMAINS: [&str; 2] = ["plumed.fr", "olicorne.org"];

/// The fixed address of `host`, when it is one of Plumed's names.
pub fn of(host: &str) -> Option<IpAddr> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    PLUMED_DOMAINS
        .iter()
        .any(|domain| {
            host == *domain
                || host
                    .strip_suffix(domain)
                    .is_some_and(|rest| rest.ends_with('.'))
        })
        .then_some(PLUMED_SERVER)
}

/// Name resolution giving `address_of`'s answer when it has one, else the
/// system's (a redirect to another name still works).
pub struct Resolver {
    pub address_of: fn(&str) -> Option<IpAddr>,
}

impl reqwest::dns::Resolve for Resolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        // Port 0: reqwest puts the url's port in its place.
        if let Some(address) = (self.address_of)(name.as_str()) {
            let addrs: reqwest::dns::Addrs = Box::new(std::iter::once(SocketAddr::new(address, 0)));
            return Box::pin(async move { Ok(addrs) });
        }
        let name = name.as_str().to_owned();
        Box::pin(async move {
            let found = tokio::net::lookup_host((name, 0)).await?;
            let addrs: reqwest::dns::Addrs = Box::new(found.collect::<Vec<_>>().into_iter());
            Ok(addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plumed_names_and_only_them() {
        for host in [
            "plumed.fr",
            "turn.plumed.fr",
            "models.plumed.fr",
            "metrics.plumed.fr",
            "phonemic.plumed.olicorne.org",
            "models.plumed.olicorne.org",
            "Models.Plumed.FR.",
        ] {
            assert_eq!(of(host), Some(PLUMED_SERVER), "{host}");
        }
        for host in [
            "github.com",
            "huggingface.co",
            "notplumed.fr",
            "plumed.fr.example.com",
            "fr",
            "",
        ] {
            assert_eq!(of(host), None, "{host}");
        }
    }
}
