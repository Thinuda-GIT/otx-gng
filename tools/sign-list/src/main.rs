//! sign-list: create the signing key, sign and verify OTX.GNG community lists (Step 15).
//!
//! ```text
//! sign-list keygen --out <file>            new Ed25519 key (PKCS#8) written to <file>; prints the public key
//! sign-list sign <list.json> [--key <file>] writes <list.json>.sig; the key comes from --key or from the
//!                                          OTX_LIST_KEY environment variable (hex PKCS#8)
//! sign-list verify <list.json> [--pub <hex>] checks the signature (default: the keys built into OTX.GNG)
//! ```
//!
//! The private key must stay outside the repository (`.gitignore` refuses `*.pk8` and `*.key`, and
//! `keygen` refuses to write inside a git work tree). Before signing, the list is checked against
//! the schema and `validUntil` must be in the future.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// True if `p` (or a parent) holds a `.git` folder: a key there could be committed by accident.
fn inside_repo(p: &Path) -> bool {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    abs.ancestors().any(|a| a.join(".git").exists())
}

/// The signature covers the exact bytes. Git stores the list with LF endings (.gitattributes marks
/// it -text so it is never converted), so a CRLF file would be signed as bytes nobody downloads.
fn check_line_endings(bytes: &[u8]) -> Result<(), String> {
    if bytes.contains(&b'\r') {
        return Err("the list has Windows (CRLF) line endings; save it with LF endings and sign again".into());
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let out = PathBuf::from(arg(args, "--out").ok_or("keygen needs --out <file>")?);
            if inside_repo(&out) {
                return Err("refusing to write a private key inside a git repository; choose a folder outside it".into());
            }
            if out.exists() {
                return Err(format!("{} exists; refusing to overwrite a key", out.display()));
            }
            let (pk8, public) = otx_lists::generate()?;
            write_private(&out, &pk8).map_err(|e| e.to_string())?;
            println!("private key: {} (keep it secret, back it up offline)", out.display());
            println!("public key:  {public}");
            println!("Paste the public key into crates/otx-lists/keys/official.pub.");
            Ok(())
        }
        Some("sign") => {
            let list = PathBuf::from(args.get(1).ok_or("sign needs <list.json>")?);
            let key = match arg(args, "--key") {
                Some(f) => std::fs::read(&f).map_err(|e| format!("{f}: {e}"))?,
                None => otx_lists::from_hex(&std::env::var("OTX_LIST_KEY").map_err(|_| "give --key <file> or set OTX_LIST_KEY")?)
                    .ok_or("OTX_LIST_KEY is not hex")?,
            };
            let bytes = std::fs::read(&list).map_err(|e| format!("{}: {e}", list.display()))?;
            check_line_endings(&bytes)?;
            let parsed = otx_lists::parse(&bytes).map_err(|e| e.to_string())?;
            if parsed.valid_until <= now() {
                return Err("validUntil is in the past".into());
            }
            let (sig, public) = otx_lists::sign(&bytes, &key)?;
            let out = PathBuf::from(format!("{}.sig", list.display()));
            std::fs::write(&out, format!("{sig}\n")).map_err(|e| e.to_string())?;
            println!("signed version {} with {public}: {}", parsed.version, out.display());
            let built_in = otx_lists::trusted_keys();
            if !built_in.iter().any(|k| otx_lists::to_hex(k) == public) {
                eprintln!("warning: this key is not one of the keys built into OTX.GNG (crates/otx-lists/keys/official.pub); released apps will reject this signature");
            }
            Ok(())
        }
        Some("verify") => {
            let list = PathBuf::from(args.get(1).ok_or("verify needs <list.json>")?);
            let bytes = std::fs::read(&list).map_err(|e| e.to_string())?;
            let sig = std::fs::read_to_string(format!("{}.sig", list.display())).map_err(|e| e.to_string())?;
            let keys = match arg(args, "--pub") {
                Some(h) => otx_lists::keys_from(&h),
                None => otx_lists::trusted_keys(),
            };
            let l = otx_lists::verify(&bytes, sig.trim(), &keys, now(), 0).map_err(|e| e.to_string())?;
            println!("OK: version {}, {} DNS, {} relays", l.version, l.dns.len(), l.relays.len());
            Ok(())
        }
        _ => Err("usage: sign-list keygen --out <file> | sign <list.json> [--key <file>] | verify <list.json> [--pub <hex>]".into()),
    }
}

/// Writes the private key readable by its owner only on Unix (on Windows the user profile's ACLs
/// already apply).
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    std::io::Write::write_all(&mut o.open(path)?, bytes)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("sign-list: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn refuses_keys_inside_the_repo() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("x.pk8");
        // Only meaningful in a git checkout; from a source tarball keygen would really write.
        if !super::inside_repo(&p) {
            return;
        }
        assert!(super::run(&["keygen".into(), "--out".into(), p.display().to_string()]).is_err());
        assert!(!p.exists());
    }

    #[test]
    fn refuses_crlf_lists() {
        assert!(super::check_line_endings(b"{\r\n}").is_err());
        assert!(super::check_line_endings(b"{\n}").is_ok());
    }
}
