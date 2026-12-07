//! Shows the Mini HUD over the primary monitor for a few seconds (a visual check; changes nothing).
//! `cargo run -p otx-hud --example show -- neon bottomRight 5`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let style = if args.get(1).map(String::as_str) == Some("neon") {
        otx_hud::Style::Neon
    } else {
        otx_hud::Style::Minimal
    };
    let corner = match args.get(2).map(String::as_str) {
        Some("topRight") => otx_hud::Corner::TopRight,
        Some("bottomLeft") => otx_hud::Corner::BottomLeft,
        Some("bottomRight") => otx_hud::Corner::BottomRight,
        _ => otx_hud::Corner::TopLeft,
    };
    let secs: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    let hud = otx_hud::Hud::start().expect("HUD");
    let mon = otx_hud::primary_monitor();
    for i in 0..secs * 2 {
        let v = otx_hud::Values {
            fps: Some(141.0 + (i % 5) as f64),
            low1_fps: Some(97.0),
            frame_ms: Some(7.0),
            cpu_pct: Some(34.0),
            gpu_pct: Some(92.0),
            gpu_temp_c: Some(71.0),
            ping_ms: Some(28.0),
            ping_is_hop: false,
        };
        hud.update(v, style, corner, mon);
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}
