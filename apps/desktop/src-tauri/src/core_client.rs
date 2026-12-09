//! Named-pipe client for the OTX.GNG Core service.
//!
//! Before trusting the pipe, release builds verify that the process serving it is the
//! `otx-core.exe` installed next to this app (Program Files, admin-write-only). That defeats
//! pipe-name squatting by another program. Debug builds skip the check so `otx-core console --dev`
//! works from the source tree.

use otx_protocol::{
    check_len, decode, encode, CoreConnection, CoreLink, ErrorCode, Request, RequestFrame, Response, ResponseBody, ResponseFrame,
    PIPE_NAME, PROTOCOL_VERSION,
};
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::sync::Mutex;
use windows::core::PWSTR;
use windows::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::Threading::{QueryFullProcessImageNameW, PROCESS_NAME_WIN32};

const TIMEOUT: Duration = Duration::from_secs(5);
/// Starting or ending a boost and reverting stop and restart Windows services (up to 15 s each)
/// and clean memory; on a slower PC that takes far longer than `TIMEOUT`.
const SLOW_TIMEOUT: Duration = Duration::from_secs(180);

/// Requests that may run long. They get their own pipe connection (status keeps updating) and
/// `SLOW_TIMEOUT`.
fn is_slow(request: &Request) -> bool {
    matches!(
        request,
        Request::StartSession { .. } | Request::EndSession | Request::RevertAll | Request::RevertChange { .. }
    )
}

#[derive(Debug)]
pub struct ClientError {
    pub link: CoreLink,
    pub message: String,
}

impl ClientError {
    fn new(link: CoreLink, message: impl Into<String>) -> Self {
        Self {
            link,
            message: message.into(),
        }
    }
}

struct Conn {
    pipe: NamedPipeClient,
    next_id: u32,
}

/// One cached connection, re-established on demand.
#[derive(Default)]
pub struct CoreClient {
    conn: Mutex<Option<Conn>>,
}

fn server_image(pipe: &NamedPipeClient) -> Result<PathBuf, String> {
    unsafe {
        let mut pid = 0u32;
        GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid).map_err(|e| e.to_string())?;
        let h = otx_monitor::access::open(pid, otx_monitor::access::Purpose::Identify).map_err(|e| e.user_message())?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        QueryFullProcessImageNameW(h.raw(), PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map_err(|e| e.to_string())?;
        Ok(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

fn expected_core_path() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join("otx-core.exe"))
}

async fn write_frame(pipe: &mut NamedPipeClient, f: &RequestFrame) -> Result<(), ClientError> {
    let bytes = encode(f).map_err(|e| ClientError::new(CoreLink::Error, e.to_string()))?;
    pipe.write_all(&bytes)
        .await
        .map_err(|e| ClientError::new(CoreLink::Error, e.to_string()))
}

async fn read_frame(pipe: &mut NamedPipeClient) -> Result<ResponseFrame, ClientError> {
    let io = |e: std::io::Error| ClientError::new(CoreLink::Error, e.to_string());
    let mut prefix = [0u8; 4];
    pipe.read_exact(&mut prefix).await.map_err(io)?;
    let len = check_len(prefix).map_err(|e| ClientError::new(CoreLink::Error, e.to_string()))?;
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body).await.map_err(io)?;
    decode(&body).map_err(|e| ClientError::new(CoreLink::Error, e.to_string()))
}

async fn connect() -> Result<Conn, ClientError> {
    let mut tries = 0;
    let mut pipe = loop {
        match ClientOptions::new().open(PIPE_NAME) {
            Ok(p) => break p,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && tries < 10 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ClientError::new(CoreLink::NotRunning, "The OTX.GNG Core service is not running."));
            }
            Err(e) => return Err(ClientError::new(CoreLink::Error, e.to_string())),
        }
    };

    if !cfg!(debug_assertions) {
        let actual = server_image(&pipe).map_err(|e| ClientError::new(CoreLink::Untrusted, e))?;
        let expected = expected_core_path().ok_or_else(|| ClientError::new(CoreLink::Untrusted, "cannot locate otx-core.exe"))?;
        if !actual.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy()) {
            return Err(ClientError::new(
                CoreLink::Untrusted,
                format!(
                    "The pipe is served by {} instead of the installed Core. Not connecting.",
                    actual.display()
                ),
            ));
        }
    }

    let nonce = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    write_frame(
        &mut pipe,
        &RequestFrame {
            id: 1,
            request: Request::Hello {
                protocol: PROTOCOL_VERSION,
                client_nonce: nonce.clone(),
            },
        },
    )
    .await?;
    let reply = read_frame(&mut pipe).await?;
    match reply.body {
        ResponseBody::Ok(Response::Welcome(w)) if w.client_nonce == nonce => Ok(Conn { pipe, next_id: 2 }),
        ResponseBody::Ok(_) => Err(ClientError::new(CoreLink::Error, "unexpected handshake reply")),
        ResponseBody::Err(e) => {
            let link = match e.code {
                ErrorCode::VersionMismatch => CoreLink::NeedsRepair,
                ErrorCode::Unauthorized => CoreLink::Rejected,
                _ => CoreLink::Error,
            };
            Err(ClientError::new(link, e.message))
        }
    }
}

impl CoreClient {
    /// Sends one request, reconnecting once if the cached connection broke.
    /// Sends one request. Long requests (`is_slow`) go through `call_long`.
    ///
    /// Never sent twice: a request that timed out may still be running in the Core (a boost
    /// half applied), so only a broken pipe (Core restarted) is retried, on a new connection.
    pub async fn call(&self, request: Request) -> Result<Response, ClientError> {
        if is_slow(&request) {
            return self.call_long(request, SLOW_TIMEOUT).await;
        }
        let mut guard = self.conn.lock().await;
        for attempt in 0..2 {
            if guard.is_none() {
                *guard = Some(
                    tokio::time::timeout(TIMEOUT, connect())
                        .await
                        .map_err(|_| ClientError::new(CoreLink::Error, "timed out connecting to the Core"))??,
                );
            }
            let conn = guard.as_mut().expect("connected above");
            let id = conn.next_id;
            conn.next_id = conn.next_id.wrapping_add(1).max(2);
            let round_trip = async {
                write_frame(
                    &mut conn.pipe,
                    &RequestFrame {
                        id,
                        request: request.clone(),
                    },
                )
                .await?;
                read_frame(&mut conn.pipe).await
            };
            match tokio::time::timeout(TIMEOUT, round_trip).await {
                Ok(Ok(f)) if f.id == id => {
                    return match f.body {
                        ResponseBody::Ok(r) => Ok(r),
                        ResponseBody::Err(e) => Err(ClientError::new(CoreLink::Connected, format!("{:?}: {}", e.code, e.message))),
                    };
                }
                Ok(Err(_)) if attempt == 0 => {
                    *guard = None; // stale connection (Core restarted): reconnect once
                }
                Ok(Ok(_)) => {
                    *guard = None;
                    return Err(ClientError::new(CoreLink::Error, "response id mismatch"));
                }
                Ok(Err(e)) => {
                    *guard = None;
                    return Err(e);
                }
                Err(_) => {
                    // The late reply would arrive on this connection: drop it, don't resend.
                    *guard = None;
                    return Err(ClientError::new(CoreLink::Error, "the Core did not answer in time"));
                }
            }
        }
        Err(ClientError::new(CoreLink::Error, "could not reach the Core"))
    }

    /// One long request (PC Checkup's deep scan) on its own pipe connection, so the shared
    /// connection stays free for status and metrics while it runs.
    pub async fn call_long(&self, request: Request, timeout: Duration) -> Result<Response, ClientError> {
        let mut conn = tokio::time::timeout(TIMEOUT, connect())
            .await
            .map_err(|_| ClientError::new(CoreLink::Error, "timed out connecting to the Core"))??;
        let id = conn.next_id;
        let round_trip = async {
            write_frame(&mut conn.pipe, &RequestFrame { id, request }).await?;
            read_frame(&mut conn.pipe).await
        };
        match tokio::time::timeout(timeout, round_trip).await {
            Ok(Ok(f)) if f.id == id => match f.body {
                ResponseBody::Ok(r) => Ok(r),
                ResponseBody::Err(e) => Err(ClientError::new(CoreLink::Connected, format!("{:?}: {}", e.code, e.message))),
            },
            Ok(Ok(_)) => Err(ClientError::new(CoreLink::Error, "response id mismatch")),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(ClientError::new(CoreLink::Error, "the Core did not answer in time")),
        }
    }

    pub async fn connection(&self) -> CoreConnection {
        match self.call(Request::GetStatus).await {
            Ok(Response::Status(s)) => CoreConnection {
                link: CoreLink::Connected,
                message: None,
                status: Some(s),
            },
            Ok(_) => CoreConnection {
                link: CoreLink::Error,
                message: Some("unexpected reply".into()),
                status: None,
            },
            Err(e) => CoreConnection {
                link: e.link,
                message: Some(e.message),
                status: None,
            },
        }
    }
}

#[cfg(test)]
mod slow_tests {
    use super::*;

    /// A boost on a slower PC took longer than 5 s and showed "Core: Error" (and the request was
    /// sent a second time). Boost start/end and reverting must use the long timeout.
    #[test]
    fn boost_and_revert_requests_use_the_long_timeout() {
        assert!(is_slow(&Request::EndSession));
        assert!(is_slow(&Request::RevertAll));
        assert!(is_slow(&Request::RevertChange { id: "x".into() }));
        assert!(!is_slow(&Request::GetStatus));
        assert!(SLOW_TIMEOUT >= Duration::from_secs(120));
    }
}
