//! Network names: DB-IP Lite country and ASN databases (MMDB, CC BY 4.0, updated monthly).
//!
//! Nothing is bundled and nothing is looked up online: the two files are downloaded only when the
//! user asks (Settings → Network names), validated, and then read locally. Attribution
//! "IP Geolocation by DB-IP" with a link to https://db-ip.com is shown wherever the data appears.
//!
//! Source: https://db-ip.com/db/download/ip-to-country-lite and .../ip-to-asn-lite (MMDB format
//! 2.0, "compatible with free MMDB reader libraries"). The country file's fields are documented
//! there (`country.iso_code`, `country.names`); the ASN file's field names are not, so the reader
//! accepts the common MMDB ASN names (`autonomous_system_number`, `autonomous_system_organization`)
//! and returns nothing if they're absent (manual check N1).

use maxminddb::Reader;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::path::{Path, PathBuf};

pub const ATTRIBUTION: &str = "IP Geolocation by DB-IP";
pub const ATTRIBUTION_URL: &str = "https://db-ip.com";
/// Largest decompressed file accepted (the real files are about 20–40 MB).
pub const MAX_MMDB: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Country,
    Asn,
}

impl Kind {
    pub fn file(self) -> &'static str {
        match self {
            Kind::Country => "dbip-country-lite.mmdb",
            Kind::Asn => "dbip-asn-lite.mmdb",
        }
    }
    fn slug(self) -> &'static str {
        match self {
            Kind::Country => "country",
            Kind::Asn => "asn",
        }
    }
    /// The monthly download, e.g. https://download.db-ip.com/free/dbip-country-lite-2026-12.mmdb.gz
    pub fn url(self, year: i32, month: u32) -> String {
        format!(
            "https://download.db-ip.com/free/dbip-{}-lite-{year:04}-{month:02}.mmdb.gz",
            self.slug()
        )
    }
}

/// The database folder: `%LOCALAPPDATA%\OTX.GNG\geo`.
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("OTX.GNG").join("geo"))
}

/// Checks a decompressed MMDB file: format, type, age and structure.
pub fn validate(bytes: Vec<u8>, kind: Kind, now_unix: u64) -> Result<Reader<Vec<u8>>, String> {
    let r = Reader::from_source(bytes).map_err(|e| format!("not a valid MMDB file ({e})"))?;
    let m = r.metadata();
    if m.binary_format_major_version != 2 {
        return Err(format!("unsupported MMDB format version {}", m.binary_format_major_version));
    }
    let t = m.database_type.to_ascii_lowercase();
    let type_ok = match kind {
        Kind::Country => t.contains("country"),
        Kind::Asn => t.contains("asn"),
    };
    if !type_ok {
        return Err(format!("expected a {} database, got \"{}\"", kind.slug(), m.database_type));
    }
    if m.build_epoch > now_unix + 2 * 86_400 {
        return Err("the database says it was built in the future".into());
    }
    if now_unix.saturating_sub(m.build_epoch) > 3 * 365 * 86_400 {
        return Err("the database is more than 3 years old".into());
    }
    r.verify().map_err(|e| format!("the database failed its integrity check ({e})"))?;
    Ok(r)
}

/// Decompresses a downloaded `.mmdb.gz` (bounded).
pub fn gunzip(gz: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(gz)
        .take(MAX_MMDB as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("the download isn't a valid .gz file ({e})"))?;
    if out.len() > MAX_MMDB {
        return Err("the database is larger than expected".into());
    }
    Ok(out)
}

/// Validates and stores one database (atomic replace). Returns its build time.
pub fn install(dir: &Path, kind: Kind, mmdb: Vec<u8>, now_unix: u64) -> Result<u64, String> {
    let built = validate(mmdb.clone(), kind, now_unix)?.metadata().build_epoch;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.tmp", kind.file()));
    std::fs::write(&tmp, &mmdb).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(kind.file())).map_err(|e| e.to_string())?;
    Ok(built)
}

pub fn remove(dir: &Path) -> Result<(), String> {
    for k in [Kind::Country, Kind::Asn] {
        match std::fs::remove_file(dir.join(k.file())) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// ISO country code, e.g. "AU".
    pub country: Option<String>,
    /// e.g. "AS13335 Cloudflare, Inc."
    pub network: Option<String>,
    /// Private, loopback or link-local address: never looked up.
    pub private: bool,
}

#[derive(Deserialize)]
struct CountryRec<'a> {
    #[serde(borrow)]
    country: Option<IsoRec<'a>>,
}
#[derive(Deserialize)]
struct IsoRec<'a> {
    iso_code: Option<&'a str>,
}
#[derive(Deserialize)]
struct AsnRec<'a> {
    autonomous_system_number: Option<u32>,
    autonomous_system_organization: Option<&'a str>,
}

pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.octets()[0] == 100 && (v.octets()[1] & 0xC0) == 64
        }
        IpAddr::V6(v) => {
            v.is_loopback() || v.is_unspecified() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

#[derive(Default)]
pub struct Geo {
    country: Option<Reader<Vec<u8>>>,
    asn: Option<Reader<Vec<u8>>>,
}

impl Geo {
    /// Loads whatever is installed; a missing or invalid file is simply absent.
    pub fn load(dir: &Path, now_unix: u64) -> Self {
        let read = |k: Kind| {
            let bytes = std::fs::read(dir.join(k.file())).ok()?;
            Reader::from_source(bytes).ok().filter(|r| validate_quick(r, k, now_unix))
        };
        Self {
            country: read(Kind::Country),
            asn: read(Kind::Asn),
        }
    }

    pub fn from_readers(country: Option<Reader<Vec<u8>>>, asn: Option<Reader<Vec<u8>>>) -> Self {
        Self { country, asn }
    }

    pub fn available(&self) -> bool {
        self.country.is_some() || self.asn.is_some()
    }

    /// Build time of the newest loaded database.
    pub fn built(&self) -> Option<u64> {
        [&self.country, &self.asn]
            .into_iter()
            .flatten()
            .map(|r| r.metadata().build_epoch)
            .max()
    }

    pub fn lookup(&self, ip: IpAddr) -> Info {
        if is_private(ip) {
            return Info {
                private: true,
                ..Default::default()
            };
        }
        let mut out = Info::default();
        if let Some(r) = &self.country {
            if let Ok(res) = r.lookup(ip) {
                if let Ok(Some(c)) = res.decode::<CountryRec>() {
                    out.country = c.country.and_then(|x| x.iso_code).map(str::to_string);
                }
            }
        }
        if let Some(r) = &self.asn {
            if let Ok(res) = r.lookup(ip) {
                if let Ok(Some(a)) = res.decode::<AsnRec>() {
                    out.network = match (a.autonomous_system_number, a.autonomous_system_organization) {
                        (Some(n), Some(o)) => Some(format!("AS{n} {o}")),
                        (Some(n), None) => Some(format!("AS{n}")),
                        (None, Some(o)) => Some(o.to_string()),
                        (None, None) => None,
                    };
                }
            }
        }
        out
    }
}

/// Load-time check (the full integrity check ran when the file was installed).
fn validate_quick(r: &Reader<Vec<u8>>, kind: Kind, now_unix: u64) -> bool {
    let m = r.metadata();
    let t = m.database_type.to_ascii_lowercase();
    m.binary_format_major_version == 2
        && match kind {
            Kind::Country => t.contains("country"),
            Kind::Asn => t.contains("asn"),
        }
        && m.build_epoch <= now_unix + 2 * 86_400
}

/// Month to try first and the one before it (DB-IP publishes early in the month).
pub fn months(now_unix: u64) -> [(i32, u32); 2] {
    let days = (now_unix / 86_400) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    let prev = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    [(y, m), prev]
}

#[cfg(test)]
pub mod testdb {
    //! A tiny MMDB writer for tests (MaxMind DB format 2.0), so no real database is needed.

    pub enum V<'a> {
        S(&'a str),
        U32(u32),
        U16(u16),
        U64(u64),
        Arr(Vec<V<'a>>),
        Map(Vec<(&'a str, V<'a>)>),
    }

    fn ctrl(out: &mut Vec<u8>, ty: u8, size: usize) {
        assert!(size < 29 + 256);
        let (low, extra) = if size < 29 {
            (size as u8, None)
        } else {
            (29u8, Some((size - 29) as u8))
        };
        if ty <= 7 {
            out.push((ty << 5) | low);
        } else {
            out.push(low);
            out.push(ty - 7);
        }
        out.extend(extra);
    }

    pub fn enc(v: &V, out: &mut Vec<u8>) {
        match v {
            V::S(s) => {
                ctrl(out, 2, s.len());
                out.extend_from_slice(s.as_bytes());
            }
            V::U16(n) => {
                ctrl(out, 5, 2);
                out.extend_from_slice(&n.to_be_bytes());
            }
            V::U32(n) => {
                ctrl(out, 6, 4);
                out.extend_from_slice(&n.to_be_bytes());
            }
            V::U64(n) => {
                ctrl(out, 9, 8);
                out.extend_from_slice(&n.to_be_bytes());
            }
            V::Arr(a) => {
                ctrl(out, 11, a.len());
                for x in a {
                    enc(x, out);
                }
            }
            V::Map(m) => {
                ctrl(out, 7, m.len());
                for (k, x) in m {
                    enc(&V::S(k), out);
                    enc(x, out);
                }
            }
        }
    }

    /// An IPv6 database (like DB-IP's) with one IPv4 network `a.0.0.0/8` mapped to `record`.
    pub fn build(db_type: &str, build_epoch: u64, first_octet: u8, record: &V) -> Vec<u8> {
        // Path: 96 zero bits (IPv4 in IPv6) then the 8 bits of the first octet.
        let bits: Vec<u8> = std::iter::repeat_n(0u8, 96)
            .chain((0..8).rev().map(|i| (first_octet >> i) & 1))
            .collect();
        let node_count = bits.len() as u32;
        let mut data = Vec::new();
        enc(record, &mut data);
        let data_ptr = node_count + 16; // data offset 0
        let mut tree = Vec::new();
        for (i, b) in bits.iter().enumerate() {
            let next = if i + 1 == bits.len() { data_ptr } else { i as u32 + 1 };
            let (l, r) = if *b == 0 { (next, node_count) } else { (node_count, next) };
            tree.extend_from_slice(&l.to_be_bytes()[1..]);
            tree.extend_from_slice(&r.to_be_bytes()[1..]);
        }
        let mut out = tree;
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&data);
        out.extend_from_slice(b"\xAB\xCD\xEFMaxMind.com");
        let md = V::Map(vec![
            ("binary_format_major_version", V::U16(2)),
            ("binary_format_minor_version", V::U16(0)),
            ("build_epoch", V::U64(build_epoch)),
            ("database_type", V::S(db_type)),
            ("description", V::Map(vec![("en", V::S("test"))])),
            ("ip_version", V::U16(6)),
            ("languages", V::Arr(vec![V::S("en")])),
            ("node_count", V::U32(node_count)),
            ("record_size", V::U16(24)),
        ]);
        enc(&md, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testdb::{build, V};
    use super::*;

    const NOW: u64 = 1_796_601_600; // 2026-12-07

    fn country_db(epoch: u64) -> Vec<u8> {
        build(
            "DBIP-Country-Lite",
            epoch,
            203,
            &V::Map(vec![(
                "country",
                V::Map(vec![("iso_code", V::S("AU")), ("names", V::Map(vec![("en", V::S("Australia"))]))]),
            )]),
        )
    }
    fn asn_db() -> Vec<u8> {
        build(
            "DBIP-ASN-Lite (compat=GeoLite2-ASN)",
            NOW - 86_400,
            203,
            &V::Map(vec![
                ("autonomous_system_number", V::U32(64500)),
                ("autonomous_system_organization", V::S("Example Net")),
            ]),
        )
    }

    #[test]
    fn synthetic_databases_validate_and_look_up() {
        let c = validate(country_db(NOW - 86_400), Kind::Country, NOW).unwrap();
        let a = validate(asn_db(), Kind::Asn, NOW).unwrap();
        let g = Geo::from_readers(Some(c), Some(a));
        let hit = g.lookup("203.0.113.9".parse().unwrap());
        assert_eq!(hit.country.as_deref(), Some("AU"));
        assert_eq!(hit.network.as_deref(), Some("AS64500 Example Net"));
        let miss = g.lookup("8.8.8.8".parse().unwrap());
        assert_eq!(miss, Info::default());
        for p in ["192.168.1.1", "10.0.0.1", "127.0.0.1", "100.72.0.1", "fe80::1", "fd00::1"] {
            assert!(g.lookup(p.parse().unwrap()).private, "{p}");
        }
        assert_eq!(g.built(), Some(NOW - 86_400));
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(validate(b"not a database".to_vec(), Kind::Country, NOW)
            .unwrap_err()
            .contains("not a valid MMDB"));
        assert!(validate(asn_db(), Kind::Country, NOW)
            .unwrap_err()
            .contains("expected a country database"));
        assert!(validate(country_db(NOW + 10 * 86_400), Kind::Country, NOW)
            .unwrap_err()
            .contains("future"));
        assert!(validate(country_db(NOW - 4 * 365 * 86_400), Kind::Country, NOW)
            .unwrap_err()
            .contains("3 years"));
        // Corrupt the tree: the integrity check catches it.
        let mut bad = country_db(NOW);
        bad[3] = 0xff;
        bad[4] = 0xff;
        bad[5] = 0xff;
        assert!(validate(bad, Kind::Country, NOW).is_err());
        assert!(gunzip(b"plain").is_err());
    }

    #[test]
    fn install_load_and_remove() {
        let d = std::env::temp_dir().join(format!("otx-geo-test-{}", std::process::id()));
        let gz = {
            use std::io::Write;
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(&country_db(NOW)).unwrap();
            e.finish().unwrap()
        };
        install(&d, Kind::Country, gunzip(&gz).unwrap(), NOW).unwrap();
        assert!(install(&d, Kind::Asn, country_db(NOW), NOW).is_err(), "wrong kind is refused");
        let g = Geo::load(&d, NOW);
        assert!(g.available());
        assert_eq!(g.lookup("203.1.2.3".parse().unwrap()).country.as_deref(), Some("AU"));
        remove(&d).unwrap();
        assert!(!Geo::load(&d, NOW).available());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn download_urls_and_months() {
        assert_eq!(
            Kind::Country.url(2026, 12),
            "https://download.db-ip.com/free/dbip-country-lite-2026-12.mmdb.gz"
        );
        assert_eq!(
            Kind::Asn.url(2027, 1),
            "https://download.db-ip.com/free/dbip-asn-lite-2027-01.mmdb.gz"
        );
        assert_eq!(months(NOW), [(2026, 12), (2026, 11)]);
        assert_eq!(months(1_798_761_600), [(2027, 1), (2026, 12)]); // 2027-01-01
        assert_eq!(months(951_782_400), [(2000, 2), (2000, 1)]); // 2000-02-29
    }
}
