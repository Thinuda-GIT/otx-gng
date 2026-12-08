//! Control frames (Step 15): ping, health/version and the "Would a relay help?" probe. Every one is
//! authenticated with the client's token, like data frames, so the relay answers no one else (and
//! can't be used to reflect traffic at a third party).
//!
//! ```text
//! request:  "OTXC" | client_id (8) | kind (1) | nonce (8) | time_us (8) | body | tag (16)
//! reply:    "OTXc" | kind (1) | nonce (8) | status (1) | body | tag (16)
//! ```
//! `tag` = first 16 bytes of HMAC-SHA256(token, everything before the tag), in both directions:
//! the client only believes replies signed with its own token, so nobody can forge a result.
//! `time_us` (the client's clock, µs since 1970) stops replays: the relay drops a request more than
//! `MAX_SKEW` away from its own clock, or not newer than the last one it accepted for that token.
//! Bodies:
//! * ping: empty → empty;
//! * health: empty → the relay's version (UTF-8);
//! * probe: target IPv4 (4) | count (1, at most 10) → count (1) | count × round trip in ms (u16,
//!   `LOST` when no echo came back). ICMP echo only: no ports, no payload chosen by the client.
//!

use crate::tag;
use std::net::Ipv4Addr;

pub const REQUEST: &[u8; 4] = b"OTXC";
pub const REPLY: &[u8; 4] = b"OTXc";
/// At most this many echoes per probe request.
pub const MAX_PROBES: u8 = 10;
/// A probe that got no echo back.
pub const LOST: u16 = u16::MAX;
/// Requests further than this from the relay's clock are dropped (replay protection).
pub const MAX_SKEW_US: u64 = 60_000_000;
const HEAD: usize = 4 + 8 + 1 + 8 + 8;
/// Reply header: magic, kind, nonce, status.
const REPLY_HEAD: usize = 4 + 1 + 8 + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ping = 1,
    Health = 2,
    Probe = 3,
}

impl Kind {
    fn from(b: u8) -> Option<Self> {
        match b {
            1 => Some(Kind::Ping),
            2 => Some(Kind::Health),
            3 => Some(Kind::Probe),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok = 0,
    /// Private, loopback, link-local, multicast, documentation or other reserved address.
    RefusedTarget = 1,
    /// More than one probe request a second for this token (or too many pings).
    RateLimited = 2,
    /// Count of 0 or above `MAX_PROBES`, or a body of the wrong size.
    BadRequest = 3,
    /// The relay can't send ICMP echoes (no ping socket where it runs): no estimate possible.
    Unavailable = 4,
}

impl Status {
    pub fn from(b: u8) -> Option<Self> {
        match b {
            0 => Some(Status::Ok),
            1 => Some(Status::RefusedTarget),
            2 => Some(Status::RateLimited),
            3 => Some(Status::BadRequest),
            4 => Some(Status::Unavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub client_id: u64,
    pub kind: Kind,
    pub nonce: [u8; 8],
    /// The client's clock when it sent this, µs since 1970 (replay protection).
    pub time_us: u64,
    pub body: Vec<u8>,
}

/// The current time in µs since 1970.
pub fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

pub fn encode_request(token: &[u8], r: &Request) -> Vec<u8> {
    let mut v = Vec::with_capacity(HEAD + r.body.len() + 16);
    v.extend_from_slice(REQUEST);
    v.extend_from_slice(&r.client_id.to_be_bytes());
    v.push(r.kind as u8);
    v.extend_from_slice(&r.nonce);
    v.extend_from_slice(&r.time_us.to_be_bytes());
    v.extend_from_slice(&r.body);
    let t = tag(token, &v, &[]);
    v.extend_from_slice(&t);
    v
}

/// The client id, to look up its token, before verifying.
pub fn peek_client(buf: &[u8]) -> Option<u64> {
    if buf.len() < HEAD + 16 || &buf[..4] != REQUEST {
        return None;
    }
    Some(u64::from_be_bytes(buf[4..12].try_into().ok()?))
}

/// Verifies the tag with `token` and decodes; None for anything forged, truncated or unknown.
pub fn decode_request(token: &[u8], buf: &[u8]) -> Option<Request> {
    if buf.len() < HEAD + 16 || buf.len() > HEAD + 16 + 16 || &buf[..4] != REQUEST {
        return None;
    }
    let (signed, got) = buf.split_at(buf.len() - 16);
    if !same(got, &tag(token, signed, &[])) {
        return None;
    }
    Some(Request {
        client_id: u64::from_be_bytes(buf[4..12].try_into().ok()?),
        kind: Kind::from(buf[12])?,
        nonce: buf[13..21].try_into().ok()?,
        time_us: u64::from_be_bytes(buf[21..29].try_into().ok()?),
        body: signed[HEAD..].to_vec(),
    })
}

/// Constant-time comparison.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A reply signed with the client's token.
pub fn encode_reply(token: &[u8], kind: Kind, nonce: [u8; 8], status: Status, body: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(REPLY_HEAD + body.len() + 16);
    v.extend_from_slice(REPLY);
    v.push(kind as u8);
    v.extend_from_slice(&nonce);
    v.push(status as u8);
    v.extend_from_slice(body);
    let t = tag(token, &v, &[]);
    v.extend_from_slice(&t);
    v
}

/// (kind, nonce, status, body) of a reply signed with `token`; None if forged or malformed.
pub fn decode_reply<'a>(token: &[u8], buf: &'a [u8]) -> Option<(Kind, [u8; 8], Status, &'a [u8])> {
    if buf.len() < REPLY_HEAD + 16 || &buf[..4] != REPLY {
        return None;
    }
    let (signed, got) = buf.split_at(buf.len() - 16);
    if !same(got, &tag(token, signed, &[])) {
        return None;
    }
    Some((
        Kind::from(buf[4])?,
        buf[5..13].try_into().ok()?,
        Status::from(buf[13])?,
        &signed[REPLY_HEAD..],
    ))
}

pub fn probe_body(target: Ipv4Addr, count: u8) -> Vec<u8> {
    let mut b = target.octets().to_vec();
    b.push(count);
    b
}

pub fn parse_probe(body: &[u8]) -> Option<(Ipv4Addr, u8)> {
    (body.len() == 5).then(|| (Ipv4Addr::new(body[0], body[1], body[2], body[3]), body[4]))
}

pub fn encode_results(ms: &[Option<f64>]) -> Vec<u8> {
    let mut b = vec![ms.len() as u8];
    for m in ms {
        let v = m.map_or(LOST, |m| m.round().clamp(0.0, (LOST - 1) as f64) as u16);
        b.extend_from_slice(&v.to_be_bytes());
    }
    b
}

pub fn decode_results(body: &[u8]) -> Option<Vec<Option<u16>>> {
    let n = *body.first()? as usize;
    if body.len() != 1 + 2 * n {
        return None;
    }
    Some(
        body[1..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .map(|v| (v != LOST).then_some(v))
            .collect(),
    )
}

/// Addresses the relay never probes: anything that isn't a public unicast IPv4 address
/// (RFC 6890 special-purpose ranges), so the probe can't map the relay's own network.
pub fn refused_target(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || o[0] == 0 // "this network"
        || (o[0] == 100 && (o[1] & 0xC0) == 64) // 100.64.0.0/10 shared address space (CGNAT)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 protocol assignments
        || (o[0] == 198 && (o[1] & 0xFE) == 18) // 198.18.0.0/15 benchmarking
        || o[0] >= 240 // 240.0.0.0/4 reserved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_round_trip_and_reject_forgery() {
        let r = Request {
            client_id: 9,
            kind: Kind::Probe,
            nonce: [1, 2, 3, 4, 5, 6, 7, 8],
            time_us: 1_700_000_000_000_000,
            body: probe_body(Ipv4Addr::new(8, 8, 8, 8), 4),
        };
        let b = encode_request(b"token-0123456789", &r);
        assert_eq!(peek_client(&b), Some(9));
        assert_eq!(decode_request(b"token-0123456789", &b), Some(r.clone()));
        assert_eq!(decode_request(b"other-token-0000", &b), None, "wrong token");
        let mut t = b.clone();
        t[30] ^= 1; // the target address
        assert_eq!(decode_request(b"token-0123456789", &t), None, "tampered body");
        assert_eq!(decode_request(b"token-0123456789", &b[..b.len() - 1]), None, "truncated");
        let ping = Request {
            kind: Kind::Ping,
            body: vec![],
            ..r
        };
        assert_eq!(
            decode_request(b"t0k3n-t0k3n-t0k3n", &encode_request(b"t0k3n-t0k3n-t0k3n", &ping)),
            Some(ping)
        );
    }

    #[test]
    fn results_round_trip() {
        let b = encode_results(&[Some(12.4), None, Some(70000.0)]);
        assert_eq!(decode_results(&b), Some(vec![Some(12), None, Some(LOST - 1)]));
        let reply = encode_reply(b"tok", Kind::Probe, [9; 8], Status::Ok, &b);
        assert_eq!(decode_reply(b"tok", &reply), Some((Kind::Probe, [9; 8], Status::Ok, &b[..])));
        // A reply forged without the token (or for another token) is not believed.
        assert_eq!(decode_reply(b"other", &reply), None);
        let mut forged = reply.clone();
        forged[14] ^= 1;
        assert_eq!(decode_reply(b"tok", &forged), None);
        assert_eq!(decode_results(&[2, 0, 1]), None);
    }

    #[test]
    fn refuses_every_non_public_range() {
        for ip in [
            "0.0.0.0",
            "0.1.2.3",
            "10.1.2.3",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "169.254.1.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.8",
            "192.0.2.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.19.255.255",
            "198.51.100.7",
            "203.0.113.9",
            "224.0.0.1",
            "239.255.255.250",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            assert!(refused_target(ip.parse().unwrap()), "{ip} should be refused");
        }
        for ip in [
            "1.1.1.1",
            "8.8.8.8",
            "100.63.255.255",
            "100.128.0.1",
            "172.32.0.1",
            "198.20.0.1",
            "162.249.72.1",
        ] {
            assert!(!refused_target(ip.parse().unwrap()), "{ip} is public");
        }
    }
}
