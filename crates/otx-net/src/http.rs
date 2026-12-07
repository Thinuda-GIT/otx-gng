//! One HTTPS GET through WinHTTP (Windows' own TLS, certificate checks and proxy settings), used
//! only for downloads the user asked for. Locked to the hosts in [`ALLOWED`].
//!
//! Docs: https://learn.microsoft.com/windows/win32/winhttp/winhttp-sessions-overview

use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

/// (host, path prefix) pairs a download may use.
const ALLOWED: &[(&str, &str)] = &[
    ("download.db-ip.com", "/free/dbip-"),
    // The signed community list (Step 15), from the official repository.
    ("raw.githubusercontent.com", "/Thinuda-GIT/otx-gng/main/community/"),
];

/// Splits and checks an `https://host/path` URL against the allow-list.
pub fn allowed(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let ok = ALLOWED.iter().any(|(h, p)| host == *h && path.starts_with(p))
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._".contains(&b))
        && !path.contains("..");
    ok.then_some((host, path))
}

struct H(*mut c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum GetError {
    NotFound,
    Other(String),
}

impl std::fmt::Display for GetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GetError::NotFound => f.write_str("not found on the server"),
            GetError::Other(s) => f.write_str(s),
        }
    }
}

/// Downloads `url` (at most `max` bytes). `progress(received)` is called as data arrives.
pub fn get(url: &str, max: usize, progress: &mut dyn FnMut(usize)) -> Result<Vec<u8>, GetError> {
    let (host, path) = allowed(url).ok_or_else(|| GetError::Other("this address isn't allowed".into()))?;
    let e = |what: &str, err: windows::core::Error| GetError::Other(format!("{what} failed: {}", err.message()));
    unsafe {
        let session = H(WinHttpOpen(
            w!("OTX.GNG"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err(GetError::Other("WinHTTP isn't available".into()));
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 60_000);
        let conn = H(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if conn.0.is_null() {
            return Err(GetError::Other("couldn't connect".into()));
        }
        let req = H(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return Err(GetError::Other("couldn't open the request".into()));
        }
        // No redirects: a redirect could leave the allow-listed host. DB-IP serves the files directly.
        WinHttpSetOption(
            Some(req.0 as *const c_void),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()),
        )
        .map_err(|x| e("turning off redirects", x))?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(|x| e("sending the request", x))?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|x| e("receiving the response", x))?;
        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(|x| e("reading the status", x))?;
        match status {
            200 => {}
            404 => return Err(GetError::NotFound),
            s => return Err(GetError::Other(format!("the server answered {s}"))),
        }
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read).map_err(|x| e("downloading", x))?;
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() > max {
                return Err(GetError::Other("the download is larger than expected".into()));
            }
            progress(out.len());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_community_list_is_allowed_from_the_official_repository_only() {
        assert!(allowed("https://raw.githubusercontent.com/Thinuda-GIT/otx-gng/main/community/servers.v1.json.sig").is_some());
        assert!(allowed("https://raw.githubusercontent.com/someone-else/otx-gng/main/community/servers.v1.json").is_none());
        assert!(allowed("https://raw.githubusercontent.com/Thinuda-GIT/otx-gng/main/community/../x").is_none());
    }

    #[test]
    fn only_db_ip_downloads_are_allowed() {
        assert_eq!(
            allowed("https://download.db-ip.com/free/dbip-asn-lite-2026-12.mmdb.gz"),
            Some(("download.db-ip.com", "/free/dbip-asn-lite-2026-12.mmdb.gz"))
        );
        for bad in [
            "http://download.db-ip.com/free/dbip-asn-lite-2026-12.mmdb.gz",
            "https://download.db-ip.com.evil.example/free/dbip-x",
            "https://download.db-ip.com/other/file",
            "https://download.db-ip.com/free/dbip-../../x",
            "https://download.db-ip.com/free/dbip-a?b=c",
            "https://example.com/free/dbip-x",
        ] {
            assert_eq!(allowed(bad), None, "{bad}");
        }
        assert!(get("https://example.com/x", 10, &mut |_| {}).is_err());
    }
}
