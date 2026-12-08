//! Fuzz smoke (Step 17 CI job): a mutated community list or signature must never panic the
//! parser or the verifier. `cargo test -p otx-lists --release --test fuzz_smoke -- --ignored`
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

#[test]
#[ignore]
fn fuzz_smoke_lists_never_panic() {
    let seed = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../community/servers.v1.json")).unwrap();
    let iters: usize = std::env::var("OTX_FUZZ_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let mut rng = Rng(0xA076_1D64_78BD_642F);
    let keys = [[7u8; 32]];
    for _ in 0..iters {
        let mut b = seed.clone();
        for _ in 0..=rng.below(4) {
            let at = rng.below(b.len());
            match rng.below(3) {
                0 => b[at] = rng.next() as u8,
                1 => b.truncate(at.max(1)),
                _ => b.insert(at, b"{}[]\":,.0-a"[rng.below(11)]),
            }
        }
        let _ = otx_lists::parse(&b);
        let sig: String = (0..rng.below(140))
            .map(|_| char::from(b"0123456789abcdefg"[rng.below(17)]))
            .collect();
        let _ = otx_lists::verify(&b, &sig, &keys, 1_800_000_000, 0);
    }
}
