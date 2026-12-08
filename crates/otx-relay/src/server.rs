//! The relay server. One UDP socket faces clients; each (client, destination) pair gets its own
//! upstream socket so replies can be routed back. Idle sessions expire after 120 s.

use crate::control::{self, Kind, Status};
use crate::icmp::Icmp;
use crate::{decode_data, encode_reply, peek_client, Bucket, Cidr, Dedup};
use std::collections::HashMap;
use std::net::{SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::{Mutex, Semaphore};

/// Probes running at once across all clients (each holds a blocking thread for up to 10 s).
const PROBE_SLOTS: usize = 32;

#[derive(Clone)]
pub struct Config {
    pub listen: SocketAddr,
    /// client id → token
    pub clients: HashMap<u64, Vec<u8>>,
    pub allow: Vec<Cidr>,
    pub packets_per_s: f64,
    pub bytes_per_s: f64,
    /// ICMP for the probe endpoint (the system's, or a fake in tests).
    pub icmp: Arc<dyn Icmp>,
}

struct Client {
    dedup: Dedup,
    packets: Bucket,
    bytes: Bucket,
    /// Up to two recent source addresses (dual-path: two connections).
    paths: Vec<(SocketAddr, Instant)>,
    upstream: HashMap<SocketAddrV4, (Arc<UdpSocket>, Instant)>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub forwarded: u64,
    pub dropped_auth: u64,
    pub dropped_dest: u64,
    pub dropped_rate: u64,
    pub dropped_dup: u64,
    pub control_answered: u64,
    pub control_refused: u64,
    /// Control requests dropped as replays (old, from the future, or already seen).
    pub dropped_replay: u64,
}

/// Per-token limits for control frames.
struct Limits {
    /// Pings and health checks: 10 a second, bursts of 20.
    pings: Bucket,
    /// Probe requests: 1 a second (Step 15), and only one running at a time.
    probes: Bucket,
    probing: Arc<AtomicBool>,
    /// Newest request time accepted (replay protection).
    last_time_us: u64,
    /// When a "rate limited" reply last went out: at most one a second, so a flood of copies
    /// can't turn the relay into a reflector.
    last_limited: Option<Instant>,
}

/// Clears a client's "probe running" flag when the probe ends, however it ends.
struct Probing(Arc<AtomicBool>);
impl Drop for Probing {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub struct Relay {
    pub socket: Arc<UdpSocket>,
    cfg: Config,
    clients: Mutex<HashMap<u64, Client>>,
    pub stats: Mutex<Stats>,
    limits: Mutex<HashMap<u64, Limits>>,
    probe_slots: Arc<Semaphore>,
}

impl Relay {
    pub async fn bind(cfg: Config) -> std::io::Result<Arc<Self>> {
        let socket = Arc::new(UdpSocket::bind(cfg.listen).await?);
        Ok(Arc::new(Self {
            socket,
            cfg,
            clients: Mutex::new(HashMap::new()),
            stats: Mutex::new(Stats::default()),
            limits: Mutex::new(HashMap::new()),
            probe_slots: Arc::new(Semaphore::new(PROBE_SLOTS)),
        }))
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Main loop: never returns unless the socket fails.
    pub async fn run(self: Arc<Self>) -> std::io::Result<()> {
        let mut buf = vec![0u8; 2048];
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                me.expire().await;
            }
        });
        loop {
            let (n, from) = self.socket.recv_from(&mut buf).await?;
            self.handle(&buf[..n], from).await;
        }
    }

    async fn expire(&self) {
        let mut c = self.clients.lock().await;
        for cl in c.values_mut() {
            cl.upstream.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(120));
            cl.paths.retain(|(_, t)| t.elapsed() < Duration::from_secs(120));
        }
        c.retain(|_, cl| !cl.paths.is_empty());
    }

    async fn handle(self: &Arc<Self>, pkt: &[u8], from: SocketAddr) {
        if pkt.starts_with(control::REQUEST) {
            self.handle_control(pkt, from).await;
            return;
        }
        let Some(id) = peek_client(pkt) else { return };
        let Some(token) = self.cfg.clients.get(&id) else {
            self.stats.lock().await.dropped_auth += 1;
            return;
        };
        let Some(f) = decode_data(token, pkt) else {
            self.stats.lock().await.dropped_auth += 1;
            return;
        };
        if !self.cfg.allow.iter().any(|c| c.contains(*f.dest.ip())) {
            self.stats.lock().await.dropped_dest += 1;
            return;
        }
        let up = {
            let mut clients = self.clients.lock().await;
            let cl = clients.entry(id).or_insert_with(|| Client {
                dedup: Dedup::default(),
                packets: Bucket::new(self.cfg.packets_per_s, self.cfg.packets_per_s),
                bytes: Bucket::new(self.cfg.bytes_per_s, self.cfg.bytes_per_s),
                paths: Vec::new(),
                upstream: HashMap::new(),
            });
            // A duplicate only refreshes a path the client already uses. A new return path is learned
            // only from a fresh, in-budget packet, so a replayed frame from a spoofed source can't
            // make the relay send game traffic to someone else (D-v3-32).
            let known = cl.paths.iter().position(|(a, _)| *a == from);
            if !cl.dedup.accept(f.seq) {
                if let Some(i) = known {
                    cl.paths[i].1 = Instant::now();
                }
                drop(clients);
                self.stats.lock().await.dropped_dup += 1;
                return;
            }
            if !cl.packets.take(1.0) || !cl.bytes.take(f.payload.len() as f64) {
                drop(clients);
                self.stats.lock().await.dropped_rate += 1;
                return;
            }
            match known {
                Some(i) => cl.paths[i].1 = Instant::now(),
                None => {
                    cl.paths.push((from, Instant::now()));
                    if cl.paths.len() > 2 {
                        cl.paths.remove(0);
                    }
                }
            }
            match cl.upstream.get_mut(&f.dest) {
                Some((s, t)) => {
                    *t = Instant::now();
                    s.clone()
                }
                None => {
                    let Ok(s) = UdpSocket::bind("0.0.0.0:0").await.map(Arc::new) else {
                        return;
                    };
                    cl.upstream.insert(f.dest, (s.clone(), Instant::now()));
                    self.spawn_return_path(id, f.dest, s.clone());
                    s
                }
            }
        };
        if up.send_to(&f.payload, f.dest).await.is_ok() {
            self.stats.lock().await.forwarded += 1;
        }
    }

    async fn handle_control(self: &Arc<Self>, pkt: &[u8], from: SocketAddr) {
        let Some(id) = control::peek_client(pkt) else { return };
        let Some(token) = self.cfg.clients.get(&id) else {
            self.stats.lock().await.dropped_auth += 1;
            return;
        };
        let Some(req) = control::decode_request(token, pkt) else {
            self.stats.lock().await.dropped_auth += 1;
            return; // no reply to anyone without a valid token
        };
        let now = control::now_us();
        // None: a replay, dropped without a word. Some(false): over the limit.
        let verdict = {
            let mut l = self.limits.lock().await;
            let l = l.entry(id).or_insert_with(|| Limits {
                pings: Bucket::new(10.0, 20.0),
                probes: Bucket::new(1.0, 1.0),
                probing: Arc::new(AtomicBool::new(false)),
                last_time_us: 0,
                last_limited: None,
            });
            if req.time_us.abs_diff(now) > control::MAX_SKEW_US || req.time_us <= l.last_time_us {
                None
            } else {
                l.last_time_us = req.time_us;
                let ok = match req.kind {
                    Kind::Probe => !l.probing.load(Ordering::Acquire) && l.probes.take(1.0),
                    _ => l.pings.take(1.0),
                };
                // Say "rate limited" at most once a second per client; drop the rest silently.
                let tell = !ok && l.last_limited.is_none_or(|t| t.elapsed() >= Duration::from_secs(1));
                if tell {
                    l.last_limited = Some(Instant::now());
                }
                Some((ok, tell, l.probing.clone()))
            }
        };
        let Some((allowed, tell, probing)) = verdict else {
            self.stats.lock().await.dropped_replay += 1;
            return;
        };
        let reply = |status: Status, body: &[u8]| control::encode_reply(token, req.kind, req.nonce, status, body);
        if !allowed {
            self.stats.lock().await.control_refused += 1;
            if tell {
                let _ = self.socket.send_to(&reply(Status::RateLimited, &[]), from).await;
            }
            return;
        }
        let out = match req.kind {
            Kind::Ping if req.body.is_empty() => reply(Status::Ok, &[]),
            Kind::Health if req.body.is_empty() => reply(Status::Ok, crate::VERSION.as_bytes()),
            Kind::Probe => match control::parse_probe(&req.body) {
                Some((_, n)) if n == 0 || n > control::MAX_PROBES => reply(Status::BadRequest, &[]),
                Some((target, _)) if control::refused_target(target) => {
                    self.stats.lock().await.control_refused += 1;
                    reply(Status::RefusedTarget, &[])
                }
                Some(_) if !self.cfg.icmp.available() => reply(Status::Unavailable, &[]),
                Some((target, n)) => {
                    let Ok(slot) = self.probe_slots.clone().try_acquire_owned() else {
                        // Busy with other clients' probes: same answer as the per-client limit.
                        self.stats.lock().await.control_refused += 1;
                        let _ = self.socket.send_to(&reply(Status::RateLimited, &[]), from).await;
                        return;
                    };
                    probing.store(true, Ordering::Release);
                    let running = Probing(probing);
                    // Echoes take up to a second each: off the receive loop.
                    let me = self.clone();
                    let (kind, nonce, token) = (req.kind, req.nonce, token.clone());
                    tokio::spawn(async move {
                        let icmp = me.cfg.icmp.clone();
                        let ms = tokio::task::spawn_blocking(move || {
                            (0..n).map(|_| icmp.echo(target, Duration::from_secs(1))).collect::<Vec<_>>()
                        })
                        .await
                        .unwrap_or_default();
                        drop((slot, running));
                        let r = control::encode_reply(&token, kind, nonce, Status::Ok, &control::encode_results(&ms));
                        let _ = me.socket.send_to(&r, from).await;
                        me.stats.lock().await.control_answered += 1;
                    });
                    return;
                }
                None => reply(Status::BadRequest, &[]),
            },
            _ => reply(Status::BadRequest, &[]),
        };
        let _ = self.socket.send_to(&out, from).await;
        self.stats.lock().await.control_answered += 1;
    }

    /// Replies from the game server go back to every recent client path.
    fn spawn_return_path(self: &Arc<Self>, id: u64, dest: SocketAddrV4, up: Arc<UdpSocket>) {
        let me = self.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            loop {
                let r = tokio::time::timeout(Duration::from_secs(130), up.recv_from(&mut buf)).await;
                let Ok(Ok((n, src))) = r else { return };
                if src != SocketAddr::V4(dest) {
                    continue; // only the server this socket was opened for
                }
                let paths: Vec<SocketAddr> = me
                    .clients
                    .lock()
                    .await
                    .get(&id)
                    .map(|c| c.paths.iter().map(|(a, _)| *a).collect())
                    .unwrap_or_default();
                if paths.is_empty() {
                    return;
                }
                let reply = encode_reply(dest, &buf[..n]);
                for p in paths {
                    let _ = me.socket.send_to(&reply, p).await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{decode_results, encode_request, probe_body, Request};
    use crate::{decode_reply, encode_data, DataFrame};
    use std::net::Ipv4Addr;

    /// A pretend internet: 8.8.8.8 answers in 12 ms, everything else is silent.
    struct FakeIcmp;
    impl Icmp for FakeIcmp {
        fn echo(&self, target: Ipv4Addr, _: Duration) -> Option<f64> {
            (target == Ipv4Addr::new(8, 8, 8, 8)).then_some(12.0)
        }
    }

    /// Strictly increasing request times, like the app sends.
    fn stamp() -> u64 {
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = control::now_us();
        LAST.fetch_max(now, Ordering::SeqCst);
        LAST.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn control(kind: Kind, nonce: u8, body: Vec<u8>, token: &[u8]) -> Vec<u8> {
        encode_request(
            token,
            &Request {
                client_id: 7,
                kind,
                nonce: [nonce; 8],
                time_us: stamp(),
                body,
            },
        )
    }

    fn decode_control(b: &[u8]) -> Option<(Kind, [u8; 8], Status, &[u8])> {
        control::decode_reply(b"tok", b)
    }

    /// Echo sockets unavailable (a container without a ping socket), or slow (a silent target).
    struct NoIcmp;
    impl Icmp for NoIcmp {
        fn echo(&self, _: Ipv4Addr, _: Duration) -> Option<f64> {
            None
        }
        fn available(&self) -> bool {
            false
        }
    }
    struct SlowIcmp;
    impl Icmp for SlowIcmp {
        fn echo(&self, _: Ipv4Addr, _: Duration) -> Option<f64> {
            std::thread::sleep(Duration::from_millis(400));
            Some(5.0)
        }
    }

    async fn setup(allow: &str) -> (Arc<Relay>, SocketAddr, UdpSocket, SocketAddrV4) {
        setup_with(allow, Arc::new(FakeIcmp)).await
    }

    async fn setup_with(allow: &str, icmp: Arc<dyn Icmp>) -> (Arc<Relay>, SocketAddr, UdpSocket, SocketAddrV4) {
        // A fake "game server" that echoes.
        let game = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let game_addr = match game.local_addr().unwrap() {
            SocketAddr::V4(a) => a,
            _ => unreachable!(),
        };
        tokio::spawn(async move {
            let mut b = [0u8; 2048];
            loop {
                let (n, from) = game.recv_from(&mut b).await.unwrap();
                game.send_to(&b[..n], from).await.unwrap();
            }
        });
        let mut clients = HashMap::new();
        clients.insert(7u64, b"tok".to_vec());
        clients.insert(9u64, b"tok9".to_vec());
        let cfg = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            clients,
            allow: vec![Cidr::parse(allow).unwrap()],
            packets_per_s: 1000.0,
            bytes_per_s: 1e6,
            icmp,
        };
        let relay = Relay::bind(cfg).await.unwrap();
        let addr = relay.local_addr().unwrap();
        tokio::spawn(relay.clone().run());
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        (relay, addr, client, game_addr)
    }

    async fn recv(s: &UdpSocket) -> Option<Vec<u8>> {
        let mut b = [0u8; 2048];
        tokio::time::timeout(Duration::from_millis(500), s.recv_from(&mut b))
            .await
            .ok()
            .and_then(|r| r.ok())
            .map(|(n, _)| b[..n].to_vec())
    }

    #[tokio::test]
    async fn relays_to_allowed_servers_with_auth_and_dedup() {
        let (relay, addr, client, game) = setup("127.0.0.0/8").await;
        let f = DataFrame {
            client_id: 7,
            seq: 1,
            dest: game,
            payload: b"move".to_vec(),
        };
        // Send the same packet twice (dual path): the server must see it once.
        client.send_to(&encode_data(b"tok", &f), addr).await.unwrap();
        client.send_to(&encode_data(b"tok", &f), addr).await.unwrap();
        let r = recv(&client).await.expect("reply through the relay");
        assert_eq!(decode_reply(&r), Some((game, &b"move"[..])));
        assert!(recv(&client).await.is_none(), "duplicate was forwarded");
        let s = *relay.stats.lock().await;
        assert_eq!((s.forwarded, s.dropped_dup), (1, 1));

        // Wrong token: dropped.
        client
            .send_to(&encode_data(b"bad", &DataFrame { seq: 2, ..f.clone() }), addr)
            .await
            .unwrap();
        assert!(recv(&client).await.is_none());
        assert_eq!(relay.stats.lock().await.dropped_auth, 1);
    }

    #[tokio::test]
    async fn control_frames_need_the_token() {
        let (relay, addr, client, _) = setup("127.0.0.0/8").await;
        // Ping and health with the token are answered.
        client.send_to(&control(Kind::Ping, 1, vec![], b"tok"), addr).await.unwrap();
        let r = recv(&client).await.expect("ping reply");
        assert_eq!(decode_control(&r), Some((Kind::Ping, [1; 8], Status::Ok, &[][..])));
        client.send_to(&control(Kind::Health, 2, vec![], b"tok"), addr).await.unwrap();
        let r = recv(&client).await.expect("health reply");
        assert_eq!(
            decode_control(&r),
            Some((Kind::Health, [2; 8], Status::Ok, crate::VERSION.as_bytes()))
        );
        // A wrong token, an unknown client and the old unauthenticated ping get no reply at all.
        client.send_to(&control(Kind::Ping, 3, vec![], b"bad"), addr).await.unwrap();
        assert!(recv(&client).await.is_none());
        let unknown = encode_request(
            b"tok",
            &Request {
                client_id: 8,
                kind: Kind::Ping,
                nonce: [4; 8],
                time_us: stamp(),
                body: vec![],
            },
        );
        client.send_to(&unknown, addr).await.unwrap();
        assert!(recv(&client).await.is_none());
        client
            .send_to(&[b"OTXP".as_slice(), &[1, 2, 3, 4, 5, 6, 7, 8]].concat(), addr)
            .await
            .unwrap();
        assert!(recv(&client).await.is_none());
        assert_eq!(relay.stats.lock().await.dropped_auth, 2);
    }

    #[tokio::test]
    async fn probe_is_icmp_only_limited_and_refuses_private_targets() {
        let (_relay, addr, client, _) = setup("127.0.0.0/8").await;
        let probe = |nonce: u8, ip: [u8; 4], n: u8| control(Kind::Probe, nonce, probe_body(Ipv4Addr::from(ip), n), b"tok");
        client.send_to(&probe(1, [8, 8, 8, 8], 3), addr).await.unwrap();
        let r = recv(&client).await.expect("probe reply");
        let (kind, nonce, status, body) = decode_control(&r).unwrap();
        assert_eq!((kind, nonce, status), (Kind::Probe, [1; 8], Status::Ok));
        assert_eq!(decode_results(body), Some(vec![Some(12); 3]));
        // A second request within the same second: rate limited.
        client.send_to(&probe(2, [8, 8, 8, 8], 1), addr).await.unwrap();
        let r = recv(&client).await.unwrap();
        assert_eq!(decode_control(&r).unwrap().2, Status::RateLimited);
        tokio::time::sleep(Duration::from_millis(1100)).await;
        // Private target: refused without sending anything.
        client.send_to(&probe(3, [192, 168, 1, 1], 1), addr).await.unwrap();
        assert_eq!(decode_control(&recv(&client).await.unwrap()).unwrap().2, Status::RefusedTarget);
        tokio::time::sleep(Duration::from_millis(1100)).await;
        // More than 10 echoes: refused.
        client.send_to(&probe(4, [8, 8, 8, 8], 11), addr).await.unwrap();
        assert_eq!(decode_control(&recv(&client).await.unwrap()).unwrap().2, Status::BadRequest);
        tokio::time::sleep(Duration::from_millis(1100)).await;
        // A target that ignores ICMP: every echo lost (the app shows the estimate as unavailable).
        client.send_to(&probe(5, [1, 1, 1, 1], 2), addr).await.unwrap();
        let r = recv(&client).await.unwrap();
        assert_eq!(decode_results(decode_control(&r).unwrap().3), Some(vec![None, None]));
    }

    #[tokio::test]
    async fn replayed_and_stale_control_frames_are_dropped() {
        let (relay, addr, client, _) = setup("127.0.0.0/8").await;
        let ping = control(Kind::Ping, 1, vec![], b"tok");
        client.send_to(&ping, addr).await.unwrap();
        assert!(recv(&client).await.is_some());
        // The same bytes again (a captured frame): no reply, counted as a replay.
        client.send_to(&ping, addr).await.unwrap();
        assert!(recv(&client).await.is_none());
        // A correctly signed frame from two minutes ago (or ahead): dropped too.
        for t in [control::now_us() - 120_000_000, control::now_us() + 120_000_000] {
            let r = Request {
                client_id: 7,
                kind: Kind::Ping,
                nonce: [2; 8],
                time_us: t,
                body: vec![],
            };
            client.send_to(&encode_request(b"tok", &r), addr).await.unwrap();
            assert!(recv(&client).await.is_none());
        }
        assert_eq!(relay.stats.lock().await.dropped_replay, 3);
    }

    #[tokio::test]
    async fn rate_limits_are_per_client_and_one_probe_runs_at_a_time() {
        let (relay, addr, client, _) = setup_with("127.0.0.0/8", Arc::new(SlowIcmp)).await;
        let probe = |id: u64, tok: &[u8], nonce: u8| {
            encode_request(
                tok,
                &Request {
                    client_id: id,
                    kind: Kind::Probe,
                    nonce: [nonce; 8],
                    time_us: stamp(),
                    body: probe_body(Ipv4Addr::new(8, 8, 8, 8), 3),
                },
            )
        };
        // Client 7 starts a 1.2 s probe; after its 1 s token refills, a second one is still refused
        // because the first is running.
        client.send_to(&probe(7, b"tok", 1), addr).await.unwrap();
        tokio::time::sleep(Duration::from_millis(1050)).await;
        client.send_to(&probe(7, b"tok", 2), addr).await.unwrap();
        // Client 9 is not affected by client 7's limits.
        client.send_to(&probe(9, b"tok9", 3), addr).await.unwrap();
        let mut got = Vec::new();
        for _ in 0..3 {
            let mut b = [0u8; 256];
            let (n, _) = tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut b))
                .await
                .unwrap()
                .unwrap();
            let r = &b[..n];
            let d = control::decode_reply(b"tok", r)
                .or_else(|| control::decode_reply(b"tok9", r))
                .unwrap();
            got.push((d.1[0], d.2));
        }
        got.sort_by_key(|g| g.0);
        assert_eq!(got, vec![(1, Status::Ok), (2, Status::RateLimited), (3, Status::Ok)]);
        assert_eq!(relay.stats.lock().await.control_refused, 1);
    }

    #[tokio::test]
    async fn probe_says_unavailable_when_the_relay_cannot_ping() {
        let (_relay, addr, client, _) = setup_with("127.0.0.0/8", Arc::new(NoIcmp)).await;
        client
            .send_to(&control(Kind::Probe, 1, probe_body(Ipv4Addr::new(8, 8, 8, 8), 2), b"tok"), addr)
            .await
            .unwrap();
        assert_eq!(decode_control(&recv(&client).await.unwrap()).unwrap().2, Status::Unavailable);
    }

    #[tokio::test]
    async fn never_an_open_proxy() {
        let (relay, addr, client, game) = setup("203.0.113.0/24").await; // game (127.0.0.1) not allowed
        let f = DataFrame {
            client_id: 7,
            seq: 1,
            dest: game,
            payload: b"x".to_vec(),
        };
        client.send_to(&encode_data(b"tok", &f), addr).await.unwrap();
        assert!(recv(&client).await.is_none());
        assert_eq!(relay.stats.lock().await.dropped_dest, 1);
    }
}
