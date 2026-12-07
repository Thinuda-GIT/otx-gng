//! Fuzz smoke (Step 17 CI job): random and mutated frames must never panic the decoder the Core
//! runs on every pipe message. `cargo test -p otx-protocol --release --test fuzz_smoke -- --ignored`
//! (OTX_FUZZ_ITERS sets the count; CI uses 200,000).
use otx_protocol::{decode, encode, Request, RequestFrame, ResponseFrame};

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

fn mutate(rng: &mut Rng, seed: &[u8]) -> Vec<u8> {
    let mut b = seed.to_vec();
    for _ in 0..=rng.below(4) {
        match rng.below(4) {
            0 if !b.is_empty() => {
                let i = rng.below(b.len());
                b[i] = rng.next() as u8;
            }
            1 if !b.is_empty() => {
                let i = rng.below(b.len());
                b.truncate(i);
            }
            2 => {
                let i = rng.below(b.len() + 1);
                b.insert(i, b"{}[]\":,0-e"[rng.below(10)]);
            }
            _ => b.extend((0..rng.below(8)).map(|_| rng.next() as u8)),
        }
    }
    b
}

#[test]
#[ignore]
fn fuzz_smoke_frames_never_panic() {
    let seed = encode(&RequestFrame {
        id: 7,
        request: Request::Ping,
    })
    .unwrap();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for i in 0..iters() {
        let input = if i % 4 == 0 {
            (0..rng.below(64)).map(|_| rng.next() as u8).collect()
        } else {
            mutate(&mut rng, &seed)
        };
        let _ = decode::<RequestFrame>(&input);
        let _ = decode::<ResponseFrame>(&input);
    }
}
