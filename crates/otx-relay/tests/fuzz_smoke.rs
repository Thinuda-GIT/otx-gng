//! Fuzz smoke (Step 17 CI job): random and mutated control frames must never panic the relay,
//! which reads them from anyone on the internet.
//! `cargo test -p otx-relay --release --test fuzz_smoke -- --ignored`
use otx_relay::control::{
    decode_reply, decode_request, decode_results, encode_reply, encode_request, now_us, parse_probe, Kind, Request, Status,
};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn iters() -> usize {
    std::env::var("OTX_FUZZ_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000)
}

#[test]
#[ignore]
fn fuzz_smoke_control_frames_never_panic() {
    let token = b"0123456789abcdef0123456789abcdef";
    let req = encode_request(
        token,
        &Request {
            client_id: 42,
            kind: Kind::Probe,
            nonce: [1; 8],
            time_us: now_us(),
            body: vec![8, 8, 8, 8, 3],
        },
    );
    let rep = encode_reply(token, Kind::Probe, [1; 8], Status::Ok, &[0, 10, 0, 20]);
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    for i in 0..iters() {
        let seed = if i % 2 == 0 { &req } else { &rep };
        let mut b = if i % 5 == 0 {
            (0..rng.below(80)).map(|_| rng.next() as u8).collect()
        } else {
            seed.clone()
        };
        for _ in 0..=rng.below(3) {
            if b.is_empty() {
                break;
            }
            let at = rng.below(b.len());
            if rng.below(3) == 0 {
                b.truncate(at);
            } else {
                b[at] = rng.next() as u8;
            }
        }
        let _ = decode_request(token, &b);
        let _ = decode_reply(token, &b);
        let _ = parse_probe(&b);
        let _ = decode_results(&b);
    }
}
