//! Quality Test, Route Lab and Multi Internet commands (unprivileged probes; adapter preference
//! goes to the Core).

use crate::AppState;
use otx_net::probe::{self, HopResult, Stats};
use otx_protocol::{ActionResult, Request, Response};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

fn target_v4(target: &str) -> Result<std::net::Ipv4Addr, String> {
    let host = target.trim();
    if host.is_empty() || host.len() > 253 || host.contains(['/', '\\', ' ']) {
        return Err("Enter a host name or IPv4 address.".into());
    }
    probe::resolve_v4(host).ok_or_else(|| format!("Could not resolve {host} to an IPv4 address."))
}

/// `count` probes: ICMP, or TCP connect to `port` (for servers that ignore ICMP).
#[tauri::command]
pub async fn net_probe(target: String, count: u32, tcp_port: Option<u16>) -> Result<Stats, String> {
    let ip = target_v4(&target)?;
    let count = count.clamp(1, 60);
    tokio::task::spawn_blocking(move || match tcp_port {
        Some(p) => probe::tcp_series(SocketAddr::new(IpAddr::V4(ip), p), count, Duration::from_millis(250)),
        None => probe::ping_series(ip, count, Duration::from_millis(250)),
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn net_traceroute(target: String) -> Result<Vec<HopResult>, String> {
    let ip = target_v4(&target)?;
    tokio::task::spawn_blocking(move || probe::traceroute(ip, 30))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn net_mtu(target: String) -> Result<Option<u32>, String> {
    let ip = target_v4(&target)?;
    tokio::task::spawn_blocking(move || probe::path_mtu(ip))
        .await
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterHealth {
    #[serde(flatten)]
    row: otx_net::AdapterRow,
    ping_ms: Option<f64>,
    loss_pct: Option<f64>,
}

/// All real adapters; connected ones with a gateway get a 4-ping health check bound to their
/// own address (so each connection is measured separately).
#[tauri::command]
pub async fn net_adapters() -> Result<Vec<AdapterHealth>, String> {
    tokio::task::spawn_blocking(|| {
        let target = std::net::Ipv4Addr::new(1, 1, 1, 1);
        otx_net::adapters()
            .into_iter()
            .map(|row| {
                let src = row.ipv4.as_deref().and_then(|s| s.parse().ok());
                let (ping_ms, loss_pct) = if row.up && row.has_gateway {
                    let samples: Vec<Option<f64>> = (0..4)
                        .map(|_| match probe::echo(target, 128, 32, false, 1000, src) {
                            probe::Reply::Echo(ms) => Some(ms),
                            _ => None,
                        })
                        .collect();
                    let s = probe::stats(&samples);
                    (s.median_ms, Some(s.loss_pct))
                } else {
                    (None, None)
                };
                AdapterHealth { row, ping_ms, loss_pct }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Wi-Fi Doctor: read-only WLAN API facts and advice (Step 11.3).
#[tauri::command]
pub async fn net_wifi() -> Result<otx_net::wlan::WifiReport, String> {
    tokio::task::spawn_blocking(otx_net::wlan::report).await.map_err(|e| e.to_string())
}

/// Name of a running VPN client that carries all traffic, if any.
#[tauri::command]
pub async fn net_vpn() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| {
        let procs = otx_monitor::nt::snapshot(otx_monitor::nt::SHARED_MAX_AGE).unwrap_or_default();
        otx_net::VPN_PROCESSES
            .iter()
            .find(|(exe, _)| procs.iter().any(|p| p.name.eq_ignore_ascii_case(exe)))
            .map(|(_, name)| name.to_string())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn net_prefer(state: tauri::State<'_, AppState>, luid: Option<String>, dry_run: bool) -> Result<ActionResult, String> {
    let req = match luid {
        Some(luid) => Request::PreferAdapter { luid, dry_run },
        None => Request::ClearAdapterPreference,
    };
    match state.core.call(req).await {
        Ok(Response::Action(a)) => Ok(a),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) if e.link != otx_protocol::CoreLink::Connected => Err("Changing connection priority needs the OTX.GNG Core service.".into()),
        Err(e) => Err(e.message),
    }
}

/// A relay the user added: its address and the client id + token its host gave them.
async fn relay_socket(address: &str) -> Result<(tokio::net::UdpSocket, SocketAddr), String> {
    let addr: SocketAddr = tokio::net::lookup_host(address.trim())
        .await
        .map_err(|e| format!("cannot resolve {address}: {e}"))?
        .find(|a| a.is_ipv4())
        .ok_or("no IPv4 address for that relay")?;
    let sock = tokio::net::UdpSocket::bind("0.0.0.0:0").await.map_err(|e| e.to_string())?;
    Ok((sock, addr))
}

fn client_id(hex: &str) -> Result<u64, String> {
    let h = hex.trim();
    // from_str_radix also takes a leading "+": only plain hex digits here.
    if h.is_empty() || h.len() > 16 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The relay's client ID is a hexadecimal number from its host.".into());
    }
    u64::from_str_radix(h, 16).map_err(|e| e.to_string())
}

/// One authenticated control request; the reply's status and body, or None (no answer in time).
async fn relay_call(
    sock: &tokio::net::UdpSocket,
    addr: SocketAddr,
    req: &otx_relay::control::Request,
    token: &[u8],
    wait: Duration,
) -> Result<Option<(otx_relay::control::Status, Vec<u8>)>, String> {
    use otx_relay::control;
    sock.send_to(&control::encode_request(token, req), addr)
        .await
        .map_err(|e| e.to_string())?;
    let deadline = tokio::time::Instant::now() + wait;
    let mut buf = [0u8; 256];
    loop {
        let got = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await;
        let Ok(Ok((n, from))) = got else { return Ok(None) };
        if from != addr {
            continue;
        }
        // Only replies signed with our token count: nobody else can fake a result.
        if let Some((kind, nonce, status, body)) = control::decode_reply(token, &buf[..n]) {
            if kind == req.kind && nonce == req.nonce {
                return Ok(Some((status, body.to_vec())));
            }
        }
    }
}

/// A random request nonce (std's OS-seeded SipHash keys). Replies are signed, so the nonce only
/// has to tell our own requests apart.
fn nonce() -> [u8; 8] {
    use std::hash::BuildHasher;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::collections::hash_map::RandomState::new().hash_one(n).to_be_bytes()
}

/// Strictly increasing request times (the relay drops anything not newer than the last).
fn stamp() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_max(otx_relay::control::now_us(), Ordering::SeqCst);
    LAST.fetch_add(1, Ordering::SeqCst) + 1
}

/// Latency to an OTX Relay (its authenticated ping, Step 15): median of 3, or None.
#[tauri::command]
pub async fn relay_ping(address: String, client_id_hex: String, token: String) -> Result<Option<f64>, String> {
    use otx_relay::control::{Kind, Request as Ctl, Status};
    let id = client_id(&client_id_hex)?;
    let (sock, addr) = relay_socket(&address).await?;
    let mut samples = Vec::new();
    for _ in 0..3u8 {
        let req = Ctl {
            client_id: id,
            kind: Kind::Ping,
            nonce: nonce(),
            time_us: stamp(),
            body: vec![],
        };
        let t = std::time::Instant::now();
        let r = relay_call(&sock, addr, &req, token.as_bytes(), Duration::from_millis(1500)).await?;
        samples.push(matches!(r, Some((Status::Ok, _))).then(|| t.elapsed().as_secs_f64() * 1000.0));
    }
    Ok(probe::stats(&samples).median_ms)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayProbe {
    /// "ok", "refused" (private or reserved target), "rateLimited", "badRequest", "unavailable"
    /// (the relay can't send ICMP where it runs) or "noReply" (the relay didn't answer: wrong
    /// client ID or token, its clock more than a minute off, or unreachable).
    pub status: &'static str,
    /// Median of the relay's echoes to the target; None when the target ignores ICMP.
    pub target_ms: Option<f64>,
    pub sent: u8,
    pub lost: u8,
}

/// "Would a relay help?": the relay pings `target` (ICMP echo only, `count` ≤ 10) and reports.
#[tauri::command]
pub async fn relay_probe(address: String, client_id_hex: String, token: String, target: String, count: u8) -> Result<RelayProbe, String> {
    use otx_relay::control::{decode_results, probe_body, Kind, Request as Ctl, Status, MAX_PROBES};
    let id = client_id(&client_id_hex)?;
    let ip = target_v4(&target)?;
    let count = count.clamp(1, MAX_PROBES);
    let (sock, addr) = relay_socket(&address).await?;
    let req = Ctl {
        client_id: id,
        kind: Kind::Probe,
        nonce: nonce(),
        time_us: stamp(),
        body: probe_body(ip, count),
    };
    let wait = Duration::from_millis(1500 * u64::from(count));
    let out = |status, target_ms, lost| RelayProbe {
        status,
        target_ms,
        sent: count,
        lost,
    };
    Ok(match relay_call(&sock, addr, &req, token.as_bytes(), wait).await? {
        None => out("noReply", None, count),
        Some((Status::RefusedTarget, _)) => out("refused", None, count),
        Some((Status::RateLimited, _)) => out("rateLimited", None, count),
        Some((Status::BadRequest, _)) => out("badRequest", None, count),
        Some((Status::Unavailable, _)) => out("unavailable", None, count),
        Some((Status::Ok, body)) => match decode_results(&body) {
            Some(r) if r.len() == usize::from(count) => {
                let ms: Vec<Option<f64>> = r.into_iter().map(|m| m.map(f64::from)).collect();
                let lost = ms.iter().filter(|m| m.is_none()).count() as u8;
                out("ok", probe::stats(&ms).median_ms, lost)
            }
            _ => out("badRequest", None, count),
        },
    })
}
