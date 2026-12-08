//! Named-pipe server, authentication and the allow-list dispatcher.

use crate::security::{self, SecurityDescriptor};
use crate::state::CoreState;
use otx_protocol::{
    check_len, decode, encode, ErrorCode, Request, RequestFrame, Response, ResponseFrame, Welcome, PIPE_NAME, PROTOCOL_VERSION,
};
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::{watch, Semaphore};
use windows::Win32::Foundation::HANDLE;

/// At most this many UI connections at once (the app normally uses one).
const MAX_CLIENTS: usize = 8;
/// A client must send Hello within this time.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Token bucket for per-connection rate limits (IPC v2). The UI polls a few requests per
/// second and a preset applies up to ~20 tweaks at once, so these limits never bind in
/// normal use; they stop a runaway or hostile client from hammering the Core.
pub struct Bucket {
    tokens: f64,
    cap: f64,
    per_sec: f64,
    last: Instant,
}

impl Bucket {
    pub fn new(cap: f64, per_sec: f64) -> Self {
        Self {
            tokens: cap,
            cap,
            per_sec,
            last: Instant::now(),
        }
    }

    pub fn take_at(&mut self, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + dt * self.per_sec).min(self.cap);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// Requests that change the system (or start/stop privileged work) use a tighter bucket.
pub fn is_change(r: &Request) -> bool {
    !matches!(
        r,
        Request::Hello { .. }
            | Request::Ping
            | Request::GetStatus
            | Request::GetSystemInfo
            | Request::ListChanges
            | Request::ListTweaks
            | Request::GetTraffic
            | Request::GetCoreMetrics
            | Request::GetLogTail { .. }
            | Request::GetCheckupFacts { .. }
    )
}

/// The last `lines` (≤ 500) lines of the newest `core.*.log`, redacted again on the way out.
pub fn log_tail(dir: &std::path::Path, lines: u16) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    /// Only the end of the file is read, each line is capped and the whole reply stays far below
    /// the pipe's frame limit, so a huge log can't drop the app's connection (review finding).
    const READ_BYTES: u64 = 512 * 1024;
    const LINE_CHARS: usize = 2_000;
    const REPLY_BYTES: usize = 256 * 1024;
    let newest = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("core.") && n.ends_with(".log"))
        })
        .max(); // core.YYYY-MM-DD.log: the name sorts by date
    let Some(mut f) = newest.and_then(|p| std::fs::File::open(p).ok()) else {
        return Vec::new();
    };
    let len = f.metadata().map_or(0, |m| m.len());
    let start = len.saturating_sub(READ_BYTES);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.take(READ_BYTES).read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut all: Vec<&str> = text.lines().collect();
    if start > 0 && !all.is_empty() {
        all.remove(0); // probably cut in the middle
    }
    let n = usize::from(lines.min(500));
    let mut out: Vec<String> = Vec::new();
    let mut total = 0;
    for l in all[all.len().saturating_sub(n)..].iter().rev() {
        let mut line = redact_sids(&crate::security::redact(l));
        if line.chars().count() > LINE_CHARS {
            line = line.chars().take(LINE_CHARS).collect::<String>() + " …";
        }
        total += line.len();
        if total > REPLY_BYTES {
            break;
        }
        out.push(line);
    }
    out.reverse();
    out
}

/// Account SIDs (`S-1-5-21-…`) identify the user and the PC; the export shows `<sid>` instead.
fn redact_sids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find("S-1-5-21-") {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos + "S-1-5-21-".len()..];
        let end = tail.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(tail.len());
        out.push_str("<sid>");
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn create_instance(name: &str, sd: &SecurityDescriptor, first: bool) -> std::io::Result<NamedPipeServer> {
    let mut attrs = sd.attributes();
    // SAFETY: `attrs` points to a descriptor that outlives this call; tokio copies nothing from it later.
    unsafe {
        ServerOptions::new()
            .first_pipe_instance(first) // fail if someone else already owns the name (squatting)
            .reject_remote_clients(true)
            .max_instances(MAX_CLIENTS + 1)
            .create_with_security_attributes_raw(name, &mut attrs as *mut _ as *mut core::ffi::c_void)
    }
}

/// Runs until `shutdown` flips to true.
pub async fn serve(state: Arc<CoreState>, shutdown: watch::Receiver<bool>) -> anyhow::Result<()> {
    serve_on(PIPE_NAME, state, shutdown).await
}

/// Same as [serve] on a custom pipe name (used by the integration test).
pub async fn serve_on(name: &str, state: Arc<CoreState>, mut shutdown: watch::Receiver<bool>) -> anyhow::Result<()> {
    let sd = Arc::new(SecurityDescriptor::from_sddl(security::PIPE_SDDL)?);
    let mut server = create_instance(name, &sd, true)
        .map_err(|e| anyhow::anyhow!("cannot create {name} (is another Core already running, or is the name squatted?): {e}"))?;
    tracing::info!(pipe = name, "listening");
    let slots = Arc::new(Semaphore::new(MAX_CLIENTS));

    loop {
        tokio::select! {
            r = server.connect() => {
                r?;
                let connected = server;
                server = create_instance(name, &sd, false)?; // keep accepting while this client is served
                let Ok(permit) = slots.clone().try_acquire_owned() else {
                    tracing::warn!("too many clients; dropping connection");
                    continue;
                };
                let st = state.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_client(connected, st).await {
                        tracing::debug!(error = %e, "client session ended");
                    }
                    drop(permit);
                });
            }
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    tracing::info!("pipe server stopping");
                    return Ok(());
                }
            }
        }
    }
}

async fn read_frame(pipe: &mut NamedPipeServer) -> anyhow::Result<Vec<u8>> {
    let mut prefix = [0u8; 4];
    pipe.read_exact(&mut prefix).await?;
    let len = check_len(prefix)?;
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body).await?;
    Ok(body)
}

async fn write_frame(pipe: &mut NamedPipeServer, f: &ResponseFrame) -> anyhow::Result<()> {
    pipe.write_all(&encode(f)?).await?;
    pipe.flush().await?;
    Ok(())
}

async fn handle_client(mut pipe: NamedPipeServer, state: Arc<CoreState>) -> anyhow::Result<()> {
    // 1) Who is this? Ask the kernel, not the client.
    let raw = HANDLE(pipe.as_raw_handle());
    let identity = security::pipe_client_pid(raw).and_then(security::identify_process);
    let identity = match identity {
        Ok(i) => i,
        Err(e) => {
            tracing::warn!(error = %e, "could not identify pipe client");
            return Ok(());
        }
    };
    if let Err(why) = security::client_allowed(&identity, &state.core_dir, state.dev) {
        tracing::warn!(pid = identity.pid, image = %crate::security::redact(&identity.image.display().to_string()), %why, "rejected client");
        write_frame(&mut pipe, &ResponseFrame::err(0, ErrorCode::Unauthorized, why)).await?;
        return Ok(());
    }

    // 2) Hello handshake (must be first, within the timeout, matching protocol major version).
    let body = tokio::time::timeout(HELLO_TIMEOUT, read_frame(&mut pipe)).await??;
    let hello: RequestFrame = match decode(&body) {
        Ok(f) => f,
        Err(_) => {
            // A newer client's Hello may carry fields this Core does not know. Answer with the
            // version mismatch, so the app shows "needs repair" instead of "rejected".
            let (code, msg) = match foreign_hello_version(&body) {
                Some(v) if v != PROTOCOL_VERSION => (
                    ErrorCode::VersionMismatch,
                    format!("Core speaks protocol {PROTOCOL_VERSION}, client sent {v}"),
                ),
                _ => (ErrorCode::Unauthorized, "first frame must be hello".to_string()),
            };
            write_frame(&mut pipe, &ResponseFrame::err(0, code, msg)).await?;
            return Ok(());
        }
    };
    let Request::Hello { protocol, client_nonce } = hello.request else {
        write_frame(
            &mut pipe,
            &ResponseFrame::err(hello.id, ErrorCode::Unauthorized, "first frame must be hello"),
        )
        .await?;
        return Ok(());
    };
    if protocol != PROTOCOL_VERSION {
        // (Same answer as `foreign_hello_version` above for a Hello this Core cannot decode.)
        let msg = format!("Core speaks protocol {PROTOCOL_VERSION}, client sent {protocol}");
        write_frame(&mut pipe, &ResponseFrame::err(hello.id, ErrorCode::VersionMismatch, msg)).await?;
        return Ok(());
    }
    let session_id = random_hex(16);
    tracing::info!(pid = identity.pid, session = %session_id, user = %identity.user_sid, image = %crate::security::redact(&identity.image.display().to_string()), "client authenticated");
    let welcome = Welcome {
        protocol: PROTOCOL_VERSION,
        core_version: env!("CARGO_PKG_VERSION").into(),
        session_id,
        client_nonce,
    };
    write_frame(&mut pipe, &ResponseFrame::ok(hello.id, Response::Welcome(welcome))).await?;

    // 3) Request loop. Anything that is not in the Request enum fails to decode → NOT_ALLOWED.
    let mut all = Bucket::new(120.0, 60.0);
    let mut changes = Bucket::new(40.0, 10.0);
    loop {
        let body = match read_frame(&mut pipe).await {
            Ok(b) => b,
            Err(_) => return Ok(()), // client disconnected
        };
        let reply = match decode::<RequestFrame>(&body) {
            Ok(f) if !all.take_at(Instant::now()) || (is_change(&f.request) && !changes.take_at(Instant::now())) => {
                tracing::warn!(pid = identity.pid, "rate limit hit");
                ResponseFrame::err(f.id, ErrorCode::RateLimited, "too many requests; slow down")
            }
            Ok(f) => {
                let id = f.id;
                // Blocking Win32 queries run off the async reactor.
                let st = state.clone();
                let client_pid = identity.pid;
                let scope = crate::process::ClientScope {
                    session_id: identity.session_id,
                    user_sid: identity.user_sid.clone(),
                    integrity: identity.integrity,
                };
                tokio::task::spawn_blocking(move || crate::process::with_client(scope, || dispatch(&st, f, client_pid)))
                    .await
                    .unwrap_or_else(|_| ResponseFrame::err(id, ErrorCode::Internal, "handler panicked"))
            }
            Err(_) => {
                let id = serde_json::from_slice::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("id")?.as_u64())
                    .unwrap_or(0) as u32;
                tracing::warn!(pid = identity.pid, "rejected a request that is not on the allow-list");
                ResponseFrame::err(id, ErrorCode::NotAllowed, "unknown or malformed request")
            }
        };
        write_frame(&mut pipe, &reply).await?;
    }
}

/// The allow-list dispatcher: one arm per permitted request.
/// `client_pid` is the kernel-reported PID of the connected app (owner of no-game sessions).
pub fn dispatch(state: &Arc<CoreState>, f: RequestFrame, client_pid: u32) -> ResponseFrame {
    tracing::debug!(id = f.id, request = ?f.request, "request");
    match f.request {
        Request::Hello { .. } => ResponseFrame::err(f.id, ErrorCode::Validation, "already authenticated"),
        Request::Ping => ResponseFrame::ok(f.id, Response::Pong),
        Request::GetStatus => ResponseFrame::ok(f.id, Response::Status(state.status())),
        Request::GetSystemInfo => ResponseFrame::ok(f.id, Response::SystemInfo(Box::new(state.system_info()))),
        Request::ListChanges => ResponseFrame::ok(f.id, crate::actions::list_changes(state)),
        Request::SetProcessPriority { target, level, dry_run } => result(f.id, crate::actions::set_priority(state, target, level, dry_run)),
        Request::SetEfficiencyMode { target, on, dry_run } => result(f.id, crate::actions::set_efficiency(state, target, on, dry_run)),
        Request::EndProcess { target, dry_run } => result(f.id, crate::actions::end_process(state, target, dry_run)),
        Request::RevertChange { id } => result(f.id, crate::actions::revert(state, Some(&id))),
        Request::RevertAll => result(f.id, crate::actions::revert(state, None)),
        Request::ListTweaks => ResponseFrame::ok(f.id, crate::boost::list_tweaks(state)),
        Request::SetTweak { id, on, dry_run } => result(f.id, crate::boost::set_tweak(state, &id, on, dry_run)),
        Request::CleanMemory {
            methods,
            allow,
            skip,
            dry_run,
        } => result(f.id, crate::boost::clean_memory(state, &methods, &allow, &skip, dry_run)),
        Request::SetDns { servers, dry_run } => result(f.id, crate::boost::set_dns(state, &servers, dry_run)),
        Request::StartSession { game, profile, dry_run } => result(f.id, crate::session::start(state, game, &profile, dry_run, client_pid)),
        Request::EndSession => ResponseFrame::ok(f.id, crate::session::handle_end(state)),
        Request::GetCoreMetrics => ResponseFrame::ok(f.id, Response::CoreMetrics(crate::selfmetrics::collect())),
        Request::GetLogTail { lines } => ResponseFrame::ok(f.id, Response::LogTail(log_tail(&state.data_dir.join("logs"), lines))),
        Request::GetCheckupFacts { deep } => ResponseFrame::ok(f.id, Response::CheckupFacts(Box::new(crate::checkup::gather(state, deep)))),
        Request::CheckupRepair { repair, dry_run } => result(f.id, crate::checkup::repair(state, repair, dry_run)),
        Request::ListStartup => ResponseFrame::ok(f.id, Response::Startup(crate::startup::list(state))),
        Request::SetStartup {
            location,
            name,
            enable,
            dry_run,
        } => result(f.id, crate::startup::set(state, location, &name, enable, dry_run)),
        Request::SetServiceDelayed { name, delayed, dry_run } => result(f.id, crate::startup::delay(state, &name, delayed, dry_run)),
        Request::SetKeepUntouched { exes } => result(f.id, crate::keep::set(state, &exes)),
        Request::GetTraffic => match crate::traffic::snapshot() {
            Ok(t) => ResponseFrame::ok(f.id, Response::Traffic(t)),
            Err(e) => ResponseFrame::err(f.id, ErrorCode::Unsupported, e),
        },
        Request::ApplyShaper { rules, dry_run, game } => result(f.id, crate::shaper::apply(state, &rules, game.as_deref(), dry_run)),
        Request::PreferAdapter { luid, dry_run } => result(f.id, crate::netif::prefer(state, &luid, dry_run)),
        Request::StartCapture { target } => {
            // Only the process's Present calls are counted; the game is never opened.
            let alive = otx_monitor::nt::processes()
                .map(|ps| ps.iter().any(|p| p.pid == target.pid && p.create_time == target.create_time))
                .unwrap_or(false);
            if !alive {
                ResponseFrame::err(f.id, ErrorCode::Validation, "The game is no longer running.")
            } else {
                match crate::capture::start(target.pid) {
                    Ok(()) => ResponseFrame::ok(f.id, Response::Pong),
                    Err(e) => ResponseFrame::err(f.id, ErrorCode::Unsupported, e),
                }
            }
        }
        Request::StopCapture => ResponseFrame::ok(f.id, Response::Capture(crate::capture::stop())),
        Request::PeekCapture { target, seconds } => {
            let alive = || {
                otx_monitor::nt::processes()
                    .map(|ps| ps.iter().any(|p| p.pid == target.pid && p.create_time == target.create_time))
                    .unwrap_or(false)
            };
            match crate::capture::peek(target.pid, seconds.min(crate::capture::PEEK_MAX_S), alive) {
                Ok(ft) => ResponseFrame::ok(f.id, Response::Capture(ft)),
                Err(e) => ResponseFrame::err(f.id, ErrorCode::Unsupported, e),
            }
        }
        Request::EndPeek => {
            crate::capture::end_peek();
            ResponseFrame::ok(f.id, Response::Pong)
        }
        Request::ClearAdapterPreference => {
            let n = crate::netif::unprefer(state);
            ResponseFrame::ok(
                f.id,
                Response::Action(otx_protocol::ActionResult {
                    dry_run: false,
                    changes: vec![format!("{n} connections back to automatic")],
                    change_id: None,
                }),
            )
        }
        Request::RestoreInternet => {
            let n = crate::shaper::restore(state);
            ResponseFrame::ok(
                f.id,
                Response::Action(otx_protocol::ActionResult {
                    dry_run: false,
                    changes: vec![format!("{n} rules removed")],
                    change_id: None,
                }),
            )
        }
    }
}

fn result(id: u32, r: Result<Response, crate::process::ActionError>) -> ResponseFrame {
    match r {
        Ok(resp) => ResponseFrame::ok(id, resp),
        Err(e) => ResponseFrame::err(id, e.code, e.message),
    }
}

pub fn random_hex(bytes: usize) -> String {
    use rand::RngCore;
    let mut b = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut b);
    hex::encode(b)
}

/// The protocol number of a Hello frame that did not decode strictly (only read, never acted on).
fn foreign_hello_version(body: &[u8]) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    if v.get("method")?.as_str()? != "hello" {
        return None;
    }
    u32::try_from(v.get("params")?.get("protocol")?.as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    //! End-to-end IPC over a real named pipe (unique name per test run).
    use super::*;
    use crate::journal::Journal;
    use otx_protocol::{CoreMode, ResponseBody};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

    #[test]
    fn log_tail_reads_the_newest_file_last_lines_redacted() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("core.2026-12-06.log"), "old\n").unwrap();
        let lines: String = (1..=10).map(|i| format!("line {i} C:\\Users\\alice\\x\n")).collect();
        std::fs::write(d.path().join("core.2026-12-07.log"), lines).unwrap();
        let tail = log_tail(d.path(), 3);
        assert_eq!(tail.len(), 3);
        assert!(tail[0].starts_with("line 8"), "{tail:?}");
        assert!(tail.iter().all(|l| l.contains("<user>") && !l.contains("alice")), "{tail:?}");
        assert!(log_tail(&d.path().join("missing"), 10).is_empty());
    }

    #[test]
    fn log_tail_is_bounded_and_hides_sids() {
        let d = tempfile::tempdir().unwrap();
        let long = "x".repeat(5_000);
        let mut text = String::new();
        for i in 0..2_000 {
            text.push_str(&format!("{i} {long}\n"));
        }
        text.push_str("pipe client user = S-1-5-21-1004336348-1177238915-682003330-1001 ok\n");
        std::fs::write(d.path().join("core.2026-12-07.log"), text).unwrap();
        let tail = log_tail(d.path(), 500);
        let bytes: usize = tail.iter().map(String::len).sum();
        assert!(bytes <= 256 * 1024, "{bytes}");
        assert!(tail.iter().all(|l| l.chars().count() <= 2_002));
        assert_eq!(tail.last().unwrap(), "pipe client user = <sid> ok");
    }

    async fn send(c: &mut NamedPipeClient, raw: &[u8]) {
        let mut out = (raw.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(raw);
        c.write_all(&out).await.unwrap();
    }

    async fn recv(c: &mut NamedPipeClient) -> ResponseFrame {
        let mut p = [0u8; 4];
        c.read_exact(&mut p).await.unwrap();
        let mut b = vec![0u8; check_len(p).unwrap()];
        c.read_exact(&mut b).await.unwrap();
        decode(&b).unwrap()
    }

    async fn start(dev: bool) -> (String, watch::Sender<bool>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::open(dir.path()).unwrap();
        let core_dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
        let state = Arc::new(CoreState::new(
            CoreMode::Console,
            dev,
            false,
            true,
            false,
            core_dir,
            dir.path().into(),
            0,
            journal,
        ));
        let name = format!(r"\\.\pipe\otx-gng-test-{}", random_hex(8));
        let (tx, rx) = watch::channel(false);
        let n = name.clone();
        tokio::spawn(async move { serve_on(&n, state, rx).await.unwrap() });
        tokio::time::sleep(Duration::from_millis(150)).await;
        (name, tx, dir)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn handshake_requests_and_allow_list() {
        let (name, stop, _dir) = start(true).await;
        let mut c = ClientOptions::new().open(&name).unwrap();

        send(&mut c, br#"{"id":1,"method":"hello","params":{"protocol":2,"clientNonce":"n1"}}"#).await;
        match recv(&mut c).await.body {
            ResponseBody::Ok(Response::Welcome(w)) => assert_eq!(w.client_nonce, "n1"),
            other => panic!("expected welcome, got {other:?}"),
        }

        send(&mut c, br#"{"id":2,"method":"ping"}"#).await;
        assert_eq!(recv(&mut c).await, ResponseFrame::ok(2, Response::Pong));

        send(&mut c, br#"{"id":3,"method":"getStatus"}"#).await;
        match recv(&mut c).await.body {
            ResponseBody::Ok(Response::Status(s)) => assert!(s.dry_run && s.mode == CoreMode::Console),
            other => panic!("expected status, got {other:?}"),
        }

        // Not on the allow-list: rejected, and the connection stays usable.
        send(&mut c, br#"{"id":4,"method":"runCommand","params":{"cmd":"calc"}}"#).await;
        let r = recv(&mut c).await;
        assert_eq!(r.id, 4);
        assert!(matches!(r.body, ResponseBody::Err(ref e) if e.code == ErrorCode::NotAllowed));

        send(&mut c, br#"{"id":5,"method":"getSystemInfo"}"#).await;
        match recv(&mut c).await.body {
            ResponseBody::Ok(Response::SystemInfo(i)) => {
                assert!(i.ram_mb > 0, "RAM should be detected on a real machine");
                assert!(i.cpu.threads > 0);
                assert!(i.os.build >= 10240);
            }
            other => panic!("expected system info, got {other:?}"),
        }
        let _ = stop.send(true);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn first_frame_must_be_hello_and_version_must_match() {
        let (name, stop, _dir) = start(true).await;

        let mut c = ClientOptions::new().open(&name).unwrap();
        send(&mut c, br#"{"id":1,"method":"getSystemInfo"}"#).await;
        assert!(matches!(recv(&mut c).await.body, ResponseBody::Err(ref e) if e.code == ErrorCode::Unauthorized));

        let mut c = ClientOptions::new().open(&name).unwrap();
        send(&mut c, br#"{"id":1,"method":"hello","params":{"protocol":1,"clientNonce":"x"}}"#).await;
        assert!(matches!(recv(&mut c).await.body, ResponseBody::Err(ref e) if e.code == ErrorCode::VersionMismatch));

        // A newer client's Hello with fields this Core does not know: still "version mismatch".
        let mut c = ClientOptions::new().open(&name).unwrap();
        send(
            &mut c,
            br#"{"id":1,"method":"hello","params":{"protocol":3,"clientNonce":"x","features":[]}}"#,
        )
        .await;
        assert!(matches!(recv(&mut c).await.body, ResponseBody::Err(ref e) if e.code == ErrorCode::VersionMismatch));
        let _ = stop.send(true);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn non_dev_core_rejects_clients_outside_the_install_directory() {
        // The test binary is not OTX.GNG.exe, so a production-mode Core must refuse it.
        let (name, stop, _dir) = start(false).await;
        let mut c = ClientOptions::new().open(&name).unwrap();
        assert!(matches!(recv(&mut c).await.body, ResponseBody::Err(ref e) if e.code == ErrorCode::Unauthorized));
        let _ = stop.send(true);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn oversized_frames_are_refused() {
        let (name, stop, _dir) = start(true).await;
        let mut c = ClientOptions::new().open(&name).unwrap();
        send(&mut c, br#"{"id":1,"method":"hello","params":{"protocol":2,"clientNonce":"n"}}"#).await;
        let _ = recv(&mut c).await;
        // Claim a 2 MiB body: the Core must drop the connection without allocating it.
        c.write_all(&((2 * 1024 * 1024) as u32).to_le_bytes()).await.unwrap();
        let mut b = [0u8; 1];
        let closed = matches!(
            tokio::time::timeout(Duration::from_secs(3), c.read(&mut b)).await,
            Ok(Ok(0)) | Ok(Err(_))
        );
        assert!(closed, "connection should be closed after an oversized frame");
        let _ = stop.send(true);
    }

    /// 3.5: rate limits. A burst is allowed, then requests are refused until tokens refill.
    #[test]
    fn rate_limit_bucket_refuses_floods_and_refills() {
        let t0 = Instant::now();
        let mut b = Bucket::new(40.0, 10.0);
        let allowed = (0..100).filter(|_| b.take_at(t0)).count();
        assert_eq!(allowed, 40, "burst capacity");
        assert!(!b.take_at(t0));
        assert!(b.take_at(t0 + Duration::from_millis(110)), "refills at 10 per second");
        assert!(!b.take_at(t0 + Duration::from_millis(110)));
        // Never more than the cap after a long pause.
        let later = t0 + Duration::from_secs(3600);
        assert_eq!((0..100).filter(|_| b.take_at(later)).count(), 40);
    }

    #[test]
    fn every_request_that_changes_something_uses_the_change_bucket() {
        assert!(!is_change(&Request::Ping) && !is_change(&Request::GetStatus) && !is_change(&Request::ListChanges));
        assert!(is_change(&Request::EndSession));
        assert!(is_change(&Request::RestoreInternet));
        assert!(is_change(&Request::RevertAll));
    }

    /// 3.5: the pipe refuses remote clients (checked in the source, since a remote client cannot
    /// be simulated on one machine).
    #[test]
    fn pipe_rejects_remote_clients_and_squatting() {
        let src = include_str!("server.rs");
        assert!(src.contains(".reject_remote_clients(true)"));
        assert!(src.contains(".first_pipe_instance(first)"));
        assert!(!crate::security::PIPE_SDDL.contains(";;;NU)") && !crate::security::PIPE_SDDL.contains(";;;WD)"));
    }
}
