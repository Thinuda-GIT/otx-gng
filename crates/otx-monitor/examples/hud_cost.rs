//! Read-only: CPU time of the Mini HUD's sampling (system + sensors once a second).
fn cpu() -> std::time::Duration {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u).unwrap() };
    let f = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) * 100;
    std::time::Duration::from_nanos(f(k) + f(u))
}
fn main() {
    let mut m = otx_monitor::Monitor::new();
    let _ = m.system();
    std::thread::sleep(std::time::Duration::from_secs(1));
    let n = 20;
    let (mut ts, mut tg) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for _ in 0..n {
        let c0 = cpu();
        std::hint::black_box(m.system());
        let c1 = cpu();
        std::hint::black_box(m.sensors(None));
        tg += cpu() - c1;
        ts += c1 - c0;
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    println!("system(): {:?}/sample; sensors(): {:?}/sample", ts / n, tg / n);
}
