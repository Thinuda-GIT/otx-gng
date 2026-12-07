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
            std::fs::write(&out, &pk8).map_err(|e| e.to_string())?;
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
            let parsed = otx_lists::parse(&bytes).map_err(|e| e.to_string())?;
            if parsed.valid_until <= now() {
                return Err("validUntil is in the past".into());
            }
            let (sig, public) = otx_lists::sign(&bytes, &key)?;
            let out = PathBuf::from(format!("{}.sig", list.display()));
            std::fs::write(&out, format!("{sig}\n")).map_err(|e| e.to_string())?;
            println!("signed version {} with {public}: {}", parsed.version, out.display());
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
        assert!(super::inside_repo(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("x.pk8").as_path()
        ));
        assert!(super::run(&["keygen".into(), "--out".into(), format!("{}/x.pk8", env!("CARGO_MANIFEST_DIR"))]).is_err());
    }
}
