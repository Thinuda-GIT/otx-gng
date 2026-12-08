//! Signed community lists (Step 15): `community/servers.v1.json` and a detached Ed25519
//! signature over its exact bytes (`servers.v1.json.sig`, 128 hex characters).
//!
//! A downloaded list is used only if, in this order:
//! 1. the signature verifies with a public key embedded in the app (`TRUSTED_KEYS`);
//! 2. it matches the schema (`data/schemas/community_list.schema.json`, checked here field by
//!    field: kinds, lengths, addresses, https URLs);
//! 3. `validUntil` is in the future;
//! 4. its `version` is not lower than the highest version this PC has accepted (no rollback to an
//!    older, still-signed list).
//!
//! Otherwise the last accepted list (cached) or the list bundled with the app is used. The bundled
//! list is part of the signed app itself, so it is checked against the schema only.

use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, Ipv6Addr};
use ts_rs::TS;

/// Hex Ed25519 public keys whose signatures are accepted. Empty until the maintainer creates the
/// signing key (NEEDS_YOU.md): until then only the bundled list is used.
pub const TRUSTED_KEYS_HEX: &str = include_str!("../keys/official.pub");

/// The list bundled with the app (also the oldest version accepted).
pub const BUNDLED: &str = include_str!("../../../community/servers.v1.json");

pub const SCHEMA: u32 = 1;
const MAX_ENTRIES: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, rename = "CommunityList")]
pub struct List {
    pub schema: u32,
    /// Goes up with every published list.
    #[ts(type = "number")]
    pub version: u64,
    /// Unix seconds; after this the list is no longer used.
    #[ts(type = "number")]
    pub valid_until: u64,
    #[serde(default)]
    pub dns: Vec<Dns>,
    #[serde(default)]
    pub relays: Vec<Relay>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, rename = "CommunityDns")]
pub struct Dns {
    pub id: String,
    pub name: String,
    pub operator: String,
    pub ipv4: Vec<String>,
    #[serde(default)]
    pub ipv6: Vec<String>,
    /// https only.
    pub privacy_policy: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, rename = "CommunityRelay")]
pub struct Relay {
    pub id: String,
    pub name: String,
    pub operator: String,
    /// How to reach the operator (an https URL or an e-mail address), from the reviewed pull request.
    pub contact: String,
    pub region: String,
    /// host:port
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejected {
    /// No key is configured in this build (the maintainer hasn't created one yet).
    NoKey,
    BadSignature,
    Schema(String),
    Expired,
    /// Older than a list already accepted on this PC.
    Rollback {
        got: u64,
        have: u64,
    },
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rejected::NoKey => write!(f, "no signing key is configured in this build"),
            Rejected::BadSignature => write!(f, "the signature doesn't match the list (tampered, or signed with another key)"),
            Rejected::Schema(e) => write!(f, "the list doesn't match its schema: {e}"),
            Rejected::Expired => write!(f, "the list has expired"),
            Rejected::Rollback { got, have } => write!(f, "version {got} is older than version {have} already used here"),
        }
    }
}

/// The embedded public keys.
pub fn trusted_keys() -> Vec<[u8; 32]> {
    keys_from(TRUSTED_KEYS_HEX)
}

/// One 64-character hex key per line; `#` comments and blank lines ignored.
pub fn keys_from(text: &str) -> Vec<[u8; 32]> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| from_hex(l)?.try_into().ok())
        .collect()
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    // from_str_radix would also take "+f": hex digits only.
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Checks a downloaded list: signature (any trusted key), schema, expiry, rollback.
pub fn verify(bytes: &[u8], sig_hex: &str, keys: &[[u8; 32]], now_unix: u64, highest_seen: u64) -> Result<List, Rejected> {
    if keys.is_empty() {
        return Err(Rejected::NoKey);
    }
    let sig = from_hex(sig_hex).filter(|s| s.len() == 64).ok_or(Rejected::BadSignature)?;
    if !keys.iter().any(|k| UnparsedPublicKey::new(&ED25519, k).verify(bytes, &sig).is_ok()) {
        return Err(Rejected::BadSignature);
    }
    let list = parse(bytes)?;
    if list.valid_until <= now_unix {
        return Err(Rejected::Expired);
    }
    if list.version < highest_seen {
        return Err(Rejected::Rollback {
            got: list.version,
            have: highest_seen,
        });
    }
    Ok(list)
}

/// Parses and checks against the schema (no signature: for the bundled list and for signing).
pub fn parse(bytes: &[u8]) -> Result<List, Rejected> {
    let list: List = serde_json::from_slice(bytes).map_err(|e| Rejected::Schema(e.to_string()))?;
    check(&list).map_err(Rejected::Schema)?;
    Ok(list)
}

/// Invisible and direction-changing characters, which could make a name look like another.
fn is_format(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

fn text(field: &str, v: &str, max: usize) -> Result<(), String> {
    if v.trim().is_empty() || v.chars().count() > max || v.chars().any(|c| c.is_control() || is_format(c)) {
        return Err(format!("{field} must be 1-{max} printable characters"));
    }
    Ok(())
}

fn https(field: &str, v: &str) -> Result<(), String> {
    let rest = v
        .strip_prefix("https://")
        .ok_or_else(|| format!("{field} must be an https:// URL"))?;
    if rest.is_empty() || v.len() > 300 || v.contains(char::is_whitespace) {
        return Err(format!("{field} is not a valid URL"));
    }
    Ok(())
}

fn id(field: &str, v: &str) -> Result<(), String> {
    if v.is_empty() || v.len() > 40 || !v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("{field} must be 1-40 characters of a-z, 0-9 and -"));
    }
    Ok(())
}

/// A public unicast IPv4 address: none of the RFC 6890 special-purpose ranges. The same table as
/// `otx_relay::control::refused_target` (the relay doesn't depend on this crate).
pub fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xC0) == 64)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 198 && (o[1] & 0xFE) == 18)
        || o[0] >= 240)
}

/// host:port with a public DNS name or a public IPv4 address.
fn address(field: &str, v: &str) -> Result<(), String> {
    let bad = || format!("{field} must be host:port");
    let (host, port) = v.rsplit_once(':').ok_or_else(bad)?;
    let port: u16 = port.parse().map_err(|_| bad())?;
    let label_ok = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    if port == 0 || host.len() > 253 || !host.split('.').all(label_ok) {
        return Err(bad());
    }
    let public = || format!("{field} must be a public address");
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return if is_public_v4(ip) { Ok(()) } else { Err(public()) };
    }
    // A name, then: it needs a dot and a top-level label that isn't a number (Windows would read
    // "127.1" or "0x7f000001" as an address), and no local-only names.
    let h = host.to_ascii_lowercase();
    let tld = h.rsplit('.').next().unwrap_or("");
    if !h.contains('.') || tld.bytes().all(|b| b.is_ascii_digit()) || tld.starts_with("0x") {
        return Err(public());
    }
    if ["localhost", "local", "internal", "lan", "home", "arpa"].contains(&tld) {
        return Err(public());
    }
    Ok(())
}

fn check(l: &List) -> Result<(), String> {
    if l.schema != SCHEMA {
        return Err(format!("schema {} is not supported (this app reads schema {SCHEMA})", l.schema));
    }
    if l.version == 0 {
        return Err("version starts at 1".into());
    }
    if l.dns.len() + l.relays.len() > MAX_ENTRIES {
        return Err(format!("at most {MAX_ENTRIES} entries"));
    }
    let mut ids = std::collections::HashSet::new();
    for d in &l.dns {
        id("dns.id", &d.id)?;
        text("dns.name", &d.name, 60)?;
        text("dns.operator", &d.operator, 80)?;
        https("dns.privacyPolicy", &d.privacy_policy)?;
        if d.ipv4.is_empty() || d.ipv4.len() > 4 || d.ipv6.len() > 4 {
            return Err("dns needs 1-4 IPv4 and at most 4 IPv6 addresses".into());
        }
        for a in &d.ipv4 {
            let ip = a.parse::<Ipv4Addr>().map_err(|_| format!("dns.ipv4: {a} is not an IPv4 address"))?;
            if !is_public_v4(ip) {
                return Err(format!("dns.ipv4: {a} is not a public address"));
            }
        }
        for a in &d.ipv6 {
            a.parse::<Ipv6Addr>().map_err(|_| format!("dns.ipv6: {a} is not an IPv6 address"))?;
        }
        if !ids.insert(d.id.clone()) {
            return Err(format!("duplicate id {}", d.id));
        }
    }
    for r in &l.relays {
        id("relays.id", &r.id)?;
        text("relays.name", &r.name, 60)?;
        text("relays.operator", &r.operator, 80)?;
        text("relays.region", &r.region, 40)?;
        address("relays.address", &r.address)?;
        if r.contact.len() > 120 || r.contact.chars().any(|c| c.is_whitespace() || c.is_control() || is_format(c)) {
            return Err("relays.contact must be an https URL or an e-mail address (at most 120 characters)".into());
        }
        let email = r.contact.split_once('@').is_some_and(|(user, domain)| {
            !user.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !domain.contains('@')
        });
        if !email {
            https("relays.contact", &r.contact).map_err(|_| "relays.contact must be an https URL or an e-mail address".to_string())?;
        }
        if !ids.insert(r.id.clone()) {
            return Err(format!("duplicate id {}", r.id));
        }
    }
    Ok(())
}

/// Signs the exact bytes of a list with a PKCS#8 Ed25519 private key (for `tools/sign-list`).
pub fn sign(bytes: &[u8], pkcs8: &[u8]) -> Result<(String, String), String> {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| "not an Ed25519 PKCS#8 private key".to_string())?;
    Ok((to_hex(kp.sign(bytes).as_ref()), to_hex(kp.public_key().as_ref())))
}

/// A new key pair: (PKCS#8 private key, hex public key).
pub fn generate() -> Result<(Vec<u8>, String), String> {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).map_err(|_| "key generation failed".to_string())?;
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "key generation failed".to_string())?;
    Ok((pkcs8.as_ref().to_vec(), to_hex(kp.public_key().as_ref())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn list(version: u64, valid_until: u64) -> Vec<u8> {
        format!(
            r#"{{"schema":1,"version":{version},"validUntil":{valid_until},
"dns":[{{"id":"cf","name":"Cloudflare","operator":"Cloudflare, Inc.","ipv4":["1.1.1.1","1.0.0.1"],"ipv6":["2606:4700:4700::1111"],"privacyPolicy":"https://developers.cloudflare.com/1.1.1.1/privacy/public-dns-resolver/"}}],
"relays":[{{"id":"eu-1","name":"EU relay","operator":"A volunteer","contact":"https://github.com/example","region":"Europe","address":"relay.example.org:51888"}}]}}"#
        )
        .into_bytes()
    }

    fn signed(bytes: &[u8]) -> (String, [u8; 32], Vec<u8>) {
        let (pk8, pub_hex) = generate().unwrap();
        let (sig, _) = sign(bytes, &pk8).unwrap();
        (sig, from_hex(&pub_hex).unwrap().try_into().unwrap(), pk8)
    }

    #[test]
    fn a_valid_list_is_accepted() {
        let b = list(5, NOW + 86_400);
        let (sig, key, _) = signed(&b);
        let l = verify(&b, &sig, &[key], NOW, 5).unwrap();
        assert_eq!((l.version, l.dns.len(), l.relays.len()), (5, 1, 1));
    }

    #[test]
    fn a_tampered_list_is_rejected() {
        let b = list(5, NOW + 86_400);
        let (sig, key, _) = signed(&b);
        let mut t = b.clone();
        let i = t.windows(7).position(|w| w == b"1.1.1.1").unwrap();
        t[i] = b'9'; // point the resolver somewhere else
        assert_eq!(verify(&t, &sig, &[key], NOW, 0), Err(Rejected::BadSignature));
        let mut s = sig.clone().into_bytes();
        s[0] = if s[0] == b'0' { b'1' } else { b'0' };
        assert_eq!(
            verify(&b, std::str::from_utf8(&s).unwrap(), &[key], NOW, 0),
            Err(Rejected::BadSignature)
        );
        assert_eq!(verify(&b, "zz", &[key], NOW, 0), Err(Rejected::BadSignature));
    }

    #[test]
    fn an_expired_list_is_rejected() {
        let b = list(5, NOW - 1);
        let (sig, key, _) = signed(&b);
        assert_eq!(verify(&b, &sig, &[key], NOW, 0), Err(Rejected::Expired));
    }

    #[test]
    fn a_rolled_back_list_is_rejected() {
        let b = list(4, NOW + 86_400);
        let (sig, key, _) = signed(&b);
        assert_eq!(verify(&b, &sig, &[key], NOW, 5), Err(Rejected::Rollback { got: 4, have: 5 }));
    }

    #[test]
    fn a_list_signed_with_another_key_is_rejected() {
        let b = list(5, NOW + 86_400);
        let (sig, _, _) = signed(&b);
        let (_, other_pub) = generate().unwrap();
        let other: [u8; 32] = from_hex(&other_pub).unwrap().try_into().unwrap();
        assert_eq!(verify(&b, &sig, &[other], NOW, 0), Err(Rejected::BadSignature));
        assert_eq!(verify(&b, &sig, &[], NOW, 0), Err(Rejected::NoKey));
    }

    #[test]
    fn schema_violations_are_rejected_even_when_signed() {
        for bad in [
            list(5, NOW + 9).replace(b"https://github.com/example", b"http://github.com/example"),
            list(5, NOW + 9).replace(b"\"schema\":1", b"\"schema\":2"),
            list(5, NOW + 9).replace(b"relay.example.org:51888", b"192.168.1.5:51888"),
            list(5, NOW + 9).replace(b"\"1.1.1.1\"", b"\"1.1.1\""),
            list(5, NOW + 9).replace(b"\"id\":\"eu-1\"", b"\"id\":\"cf\""),
            list(5, NOW + 9).replace(b"\"region\":\"Europe\"", b"\"region\":\"Europe\",\"extra\":1"),
        ] {
            let (sig, key, _) = signed(&bad);
            assert!(
                matches!(verify(&bad, &sig, &[key], NOW, 0), Err(Rejected::Schema(_))),
                "{}",
                String::from_utf8_lossy(&bad)
            );
        }
    }

    #[test]
    fn relay_and_dns_addresses_must_be_public() {
        for bad in [
            "127.1:51888",
            "0x7f000001:51888",
            "10.1:80",
            "localhost:51888",
            "relay.local:51888",
            "100.64.0.1:51888",
            "224.0.0.1:51888",
            "240.0.0.1:51888",
            "relay:51888",
        ] {
            assert!(address("a", bad).is_err(), "{bad} should be refused");
        }
        for good in ["relay.example.org:51888", "162.249.72.1:51888", "eu1.relay.net:1"] {
            assert!(address("a", good).is_ok(), "{good}");
        }
        assert!(!is_public_v4("192.168.1.1".parse().unwrap()));
        assert!(is_public_v4("9.9.9.9".parse().unwrap()));
    }

    #[test]
    fn names_contacts_and_hex_are_strict() {
        assert!(text("n", "Relay\u{202E}gnp.exe", 60).is_err(), "bidi override");
        assert!(text("n", "Zero\u{200B}width", 60).is_err());
        assert!(text("n", "Frankfurt 1", 60).is_ok());
        assert_eq!(from_hex("+f"), None);
        assert_eq!(from_hex("0f"), Some(vec![15]));
    }

    #[test]
    fn a_newer_list_is_accepted_and_version_0_is_not() {
        let b = list(7, NOW + 100);
        let (sig, key, _) = signed(&b);
        assert_eq!(verify(&b, &sig, &[key], NOW, 5).map(|l| l.version), Ok(7));
        let z = list(0, NOW + 100);
        let (sig, key, _) = signed(&z);
        assert!(matches!(verify(&z, &sig, &[key], NOW, 0), Err(Rejected::Schema(_))));
    }

    #[test]
    fn the_bundled_list_matches_the_schema() {
        let l = parse(BUNDLED.as_bytes()).expect("bundled list");
        assert!(!l.dns.is_empty());
    }

    #[test]
    fn keys_file_format() {
        let (_, p) = generate().unwrap();
        let text = format!("# official\n\n{p}\nnot-hex\n");
        assert_eq!(keys_from(&text).len(), 1);
        assert!(keys_from(TRUSTED_KEYS_HEX).iter().all(|k| k.len() == 32));
    }

    trait Replace {
        fn replace(self, a: &[u8], b: &[u8]) -> Vec<u8>;
    }
    impl Replace for Vec<u8> {
        fn replace(self, a: &[u8], b: &[u8]) -> Vec<u8> {
            let s = String::from_utf8(self).unwrap();
            let (a, b) = (std::str::from_utf8(a).unwrap(), std::str::from_utf8(b).unwrap());
            assert!(s.contains(a), "{a}");
            s.replacen(a, b, 1).into_bytes()
        }
    }
}
