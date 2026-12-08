//! ICMP echo for the relay's probe endpoint: one echo request with a fixed, empty-ish payload
//! chosen by the relay (never by the client), one reply or a timeout.
//!
//! * Linux (the Docker image): an unprivileged ICMP datagram socket (`SOCK_DGRAM` +
//!   `IPPROTO_ICMP`). The kernel allows it for groups in `net.ipv4.ping_group_range`; Docker sets
//!   that range for containers by default (RELAY_HOSTING.md says how to check). No raw sockets, no
//!   extra capabilities.
//! * Windows: `IcmpSendEcho` (otx-net), which needs no privileges either.

use std::net::Ipv4Addr;
use std::time::Duration;

/// Sends ICMP echoes. A trait so tests can stand in a fake network.
pub trait Icmp: Send + Sync {
    /// Round trip in ms, or None (no reply within `timeout`, or ICMP not available).
    fn echo(&self, target: Ipv4Addr, timeout: Duration) -> Option<f64>;
    /// False when echoes can't be sent at all here (then "no reply" would blame the target).
    fn available(&self) -> bool {
        true
    }
}

/// The operating system's ICMP.
pub struct SystemIcmp;

impl Icmp for SystemIcmp {
    #[cfg(windows)]
    fn echo(&self, target: Ipv4Addr, timeout: Duration) -> Option<f64> {
        match otx_net::probe::echo(target, 64, 8, false, timeout.as_millis().min(5000) as u32, None) {
            otx_net::probe::Reply::Echo(ms) => Some(ms),
            _ => None,
        }
    }

    #[cfg(not(windows))]
    fn echo(&self, target: Ipv4Addr, timeout: Duration) -> Option<f64> {
        datagram_echo(target, timeout)
    }

    /// Linux: a ping socket can be opened (`net.ipv4.ping_group_range` includes this group).
    #[cfg(not(windows))]
    fn available(&self) -> bool {
        use socket2::{Domain, Protocol, Socket, Type};
        Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)).is_ok()
    }
}

static SEQ: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(1);

/// One echo over an unprivileged ICMP datagram socket (Linux). On systems without them the socket
/// can't be created and the probe reports "no reply". Compiled everywhere so it is type-checked.
#[cfg_attr(windows, allow(dead_code))]
pub fn datagram_echo(target: Ipv4Addr, timeout: Duration) -> Option<f64> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)).ok()?;
    let sock: std::net::UdpSocket = s.into();
    sock.set_read_timeout(Some(timeout)).ok()?;
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Echo request: type 8, code 0, our sequence, 8 bytes of zero payload. On a ping socket the
    // kernel replaces the identifier with the socket's and recomputes the checksum; we fill the
    // checksum in anyway so the packet is valid on its own. The kernel also only hands this socket
    // replies to its own identifier, so source address plus sequence is enough to match.
    let mut pkt = [0u8; 16];
    pkt[0] = 8;
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());
    let sum = checksum(&pkt);
    pkt[2..4].copy_from_slice(&sum.to_be_bytes());
    let t0 = std::time::Instant::now();
    sock.send_to(&pkt, (target, 0)).ok()?;
    let mut buf = [0u8; 128];
    loop {
        let left = timeout.checked_sub(t0.elapsed())?;
        sock.set_read_timeout(Some(left.max(Duration::from_millis(1)))).ok()?;
        let (n, from) = sock.recv_from(&mut buf).ok()?;
        // Datagram ICMP sockets deliver the ICMP message without the IP header.
        if n >= 8 && from.ip() == std::net::IpAddr::V4(target) && buf[0] == 0 && buf[6..8] == seq.to_be_bytes() {
            return Some(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

/// The Internet checksum (RFC 1071).
fn checksum(b: &[u8]) -> u16 {
    let mut sum: u32 = b
        .chunks(2)
        .map(|c| u32::from(u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])))
        .sum();
    while sum > 0xFFFF {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests {
    /// Linux only (CI `relay-linux`): the unprivileged ICMP socket really gets an echo back.
    #[test]
    #[ignore = "needs a Linux ping socket (net.ipv4.ping_group_range); run by CI relay-linux"]
    fn datagram_echo_reaches_loopback() {
        let ms = super::datagram_echo(std::net::Ipv4Addr::LOCALHOST, std::time::Duration::from_secs(1));
        assert!(ms.is_some(), "no echo from 127.0.0.1 over a ping socket");
    }

    #[test]
    fn checksum_matches_rfc_1071_example() {
        // An echo request with id 0, seq 1, no payload: 0x0800 + 0x0001 → !0x0801.
        assert_eq!(super::checksum(&[8, 0, 0, 0, 0, 0, 0, 1]), !0x0801);
    }
}
