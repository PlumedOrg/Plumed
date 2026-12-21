//! Plumed fork: whether this computer is on a network at all, so the
//! automatic update checks wait instead of failing on every source.
//! Written with Claude Code.

use std::net::{SocketAddr, UdpSocket};

/// Public addresses only used to ask the system for a route: connecting a
/// UDP socket picks the route and sends nothing, so nobody is contacted.
const PROBES: [&str; 2] = ["1.1.1.1:53", "[2606:4700:4700::1111]:53"];

/// Whether the system has a route to the internet (IPv4 or IPv6). False
/// with no network at all (cable unplugged, Wi-Fi off, airplane mode); true
/// on a network that blocks or filters the internet, where the checks run
/// and their failure is shown.
pub fn has_internet_route() -> bool {
    PROBES.iter().any(|probe| route_to(probe))
}

fn route_to(probe: &str) -> bool {
    let Ok(addr) = probe.parse::<SocketAddr>() else {
        return false;
    };
    let local: SocketAddr = match addr {
        SocketAddr::V4(_) => ([0, 0, 0, 0], 0).into(),
        SocketAddr::V6(_) => ([0u16; 8], 0).into(),
    };
    UdpSocket::bind(local)
        .and_then(|socket| socket.connect(addr))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probes_parse() {
        for probe in PROBES {
            assert!(probe.parse::<SocketAddr>().is_ok(), "{probe}");
        }
    }
}
