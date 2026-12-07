//! The Mini HUD window: Win32 + GDI on its own thread with its own message loop.
//!
//! Focus and z-order rules (Step 13): the window has `WS_EX_NOACTIVATE`, answers `WM_MOUSEACTIVATE`
//! with `MA_NOACTIVATE` and `WM_NCHITTEST` with `HTTRANSPARENT`, is shown with `SW_SHOWNOACTIVATE`
//! and moved with `SWP_NOACTIVATE`. Every call passes the HUD's own window handle, so no other
//! window (the game's included) is moved, raised or activated.

use crate::logic::{self, Corner, Pace, Role, Seg, Style, Values, MARGIN, MIN_INTERVAL};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, MonitorFromPoint, MonitorFromWindow,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TextOutW, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT, HGDIOBJ, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, IsWindowVisible,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, HTTRANSPARENT, HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASS: PCWSTR = w!("OTX.GNG.MiniHud");
const WM_HUD: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
/// Overall opacity (0–255): the game stays readable behind the HUD.
const ALPHA: u8 = 225;

/// A display: its rectangle in virtual-screen pixels and its DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub rect: (i32, i32, i32, i32),
    pub dpi: u32,
}

#[derive(Clone)]
struct Shared {
    values: Values,
    style: Style,
    corner: Corner,
    /// None: hidden.
    monitor: Option<Monitor>,
}

pub struct Hud {
    hwnd: isize,
    shared: Arc<Mutex<Shared>>,
    thread: Option<JoinHandle<()>>,
    stats: Arc<Stats>,
}

#[derive(Default)]
struct Stats {
    /// Updates drawn (at most one per update limit).
    updates: AtomicU64,
    /// WM_PAINTs (updates, plus repaints Windows asks for).
    paints: AtomicU64,
    /// The HUD thread's CPU time (kernel + user) in 100 ns units, read after each paint.
    cpu_100ns: AtomicU64,
}

/// Per-thread window state (each HUD has its own thread).
struct Local {
    shared: Arc<Mutex<Shared>>,
    stats: Arc<Stats>,
    min_interval: Duration,
    pace: Pace,
    fonts: Option<(u32, HFONT, HFONT)>,
    /// What WM_PAINT draws: lines of (segment, x, width), line height, padding, style, size.
    drawn: Option<Drawn>,
    size: (i32, i32),
    /// Where the window was last put (x, y, w, h); None while hidden. The window is only moved
    /// (and its topmost place re-asserted) when this changes.
    placed: Option<(i32, i32, i32, i32)>,
}

struct Drawn {
    lines: Vec<Vec<(Seg, i32)>>,
    line_h: i32,
    pad: i32,
    style: Style,
}

thread_local! {
    static LOCAL: RefCell<Option<Local>> = const { RefCell::new(None) };
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

fn background(style: Style) -> COLORREF {
    match style {
        Style::Minimal => rgb(16, 18, 22),
        Style::Neon => rgb(10, 12, 26),
    }
}

fn colour(style: Style, role: Role) -> COLORREF {
    match (style, role) {
        (Style::Minimal, Role::Label) => rgb(150, 156, 166),
        (Style::Minimal, _) => rgb(242, 244, 247),
        (Style::Neon, Role::Label) => rgb(125, 135, 180),
        (Style::Neon, Role::Value) => rgb(230, 236, 255),
        (Style::Neon, Role::Main) => rgb(0, 236, 255),
        (Style::Neon, Role::Frames) => rgb(255, 92, 205),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Hud {
    /// Creates the (hidden) HUD window on its own thread. It updates at most twice a second.
    pub fn start() -> Result<Hud, String> {
        Self::start_paced(MIN_INTERVAL)
    }

    /// As `start`, with another update limit (tests measure the cost of each paint with zero).
    pub fn start_paced(min_interval: Duration) -> Result<Hud, String> {
        let shared = Arc::new(Mutex::new(Shared {
            values: Values::default(),
            style: Style::default(),
            corner: Corner::default(),
            monitor: None,
        }));
        let stats = Arc::new(Stats::default());
        let (tx, rx) = mpsc::channel();
        let thread = {
            let shared = shared.clone();
            let stats = stats.clone();
            std::thread::Builder::new()
                .name("otx-mini-hud".into())
                .spawn(move || run(shared, stats, min_interval, tx))
                .map_err(|e| e.to_string())?
        };
        let hwnd = rx.recv().map_err(|_| "The Mini HUD window thread stopped.".to_string())??;
        Ok(Hud {
            hwnd,
            shared,
            thread: Some(thread),
            stats,
        })
    }

    /// New values and look; `monitor` None hides the HUD. Drawn at most once per update limit
    /// (later values replace waiting ones).
    pub fn update(&self, values: Values, style: Style, corner: Corner, monitor: Option<Monitor>) {
        *self.shared.lock().unwrap_or_else(|p| p.into_inner()) = Shared {
            values,
            style,
            corner,
            monitor,
        };
        // SAFETY: posting to our own window; a closed window just fails the post.
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as _)), WM_HUD, WPARAM(0), LPARAM(0)) };
    }

    pub fn hide(&self) {
        let mut s = self.shared.lock().unwrap_or_else(|p| p.into_inner());
        s.monitor = None;
        drop(s);
        // SAFETY: as above.
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as _)), WM_HUD, WPARAM(0), LPARAM(0)) };
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd
    }

    /// Updates drawn so far.
    pub fn updates(&self) -> u64 {
        self.stats.updates.load(Ordering::Acquire)
    }

    /// Paints so far (updates and Windows' own repaints).
    pub fn paints(&self) -> u64 {
        self.stats.paints.load(Ordering::Acquire)
    }

    /// CPU time the HUD thread has used so far.
    pub fn thread_cpu(&self) -> Duration {
        Duration::from_nanos(self.stats.cpu_100ns.load(Ordering::Acquire) * 100)
    }
}

impl Drop for Hud {
    fn drop(&mut self) {
        // SAFETY: our own window; WM_CLOSE destroys it on its thread and ends the loop.
        let posted = unsafe { PostMessageW(Some(HWND(self.hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok();
        if let Some(t) = self.thread.take() {
            if posted {
                let _ = t.join();
            } // otherwise the window is already gone; never wait on a loop that can't end
        }
    }
}

fn run(shared: Arc<Mutex<Shared>>, stats: Arc<Stats>, min_interval: Duration, tx: mpsc::Sender<Result<isize, String>>) {
    static REGISTER: Once = Once::new();
    // SAFETY: standard window creation on this thread; the class lives for the process.
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            let _ = tx.send(Err("GetModuleHandleW failed".into()));
            return;
        };
        REGISTER.call_once(|| {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        });
        LOCAL.with(|l| {
            *l.borrow_mut() = Some(Local {
                shared,
                stats,
                min_interval,
                pace: Pace::default(),
                fonts: None,
                drawn: None,
                size: (0, 0),
                placed: None,
            })
        });
        let hwnd = match CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("OTX.GNG Mini HUD"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(module.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                let _ = tx.send(Err(format!("Could not create the Mini HUD window: {e}")));
                return;
            }
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), ALPHA, LWA_ALPHA);
        let _ = tx.send(Ok(hwnd.0 as isize));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        LOCAL.with(|l| {
            if let Some(Local {
                fonts: Some((_, a, b)), ..
            }) = l.borrow_mut().take()
            {
                let _ = DeleteObject(HGDIOBJ(a.0));
                let _ = DeleteObject(HGDIOBJ(b.0));
            }
        });
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Clicks go through to the game, and the HUD is never activated.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_HUD => {
            apply(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_ID => {
            let _ = KillTimer(Some(hwnd), TIMER_ID);
            apply(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Draws the newest values now, or sets a timer for when the update limit allows it.
unsafe fn apply(hwnd: HWND) {
    LOCAL.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(l) = guard.as_mut() else { return };
        let s = l.shared.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let Some(mon) = s.monitor else {
            l.placed = None;
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            return;
        };
        let now = Instant::now();
        let wait = l.pace.wait(now, l.min_interval);
        if !wait.is_zero() {
            SetTimer(Some(hwnd), TIMER_ID, wait.as_millis().max(1) as u32, None);
            return;
        }
        l.pace.mark(now);
        let dpi = mon.dpi.max(96);
        let px = |v: i32| v * dpi as i32 / 96;
        if l.fonts.map(|f| f.0) != Some(dpi) {
            if let Some((_, a, b)) = l.fonts.take() {
                let _ = DeleteObject(HGDIOBJ(a.0));
                let _ = DeleteObject(HGDIOBJ(b.0));
            }
            let font = |weight: u32| {
                CreateFontW(
                    -px(14),
                    0,
                    0,
                    0,
                    weight as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    FF_SWISS.0 as u32,
                    w!("Segoe UI"),
                )
            };
            l.fonts = Some((dpi, font(FW_NORMAL.0), font(FW_SEMIBOLD.0)));
        }
        let (_, regular, bold) = l.fonts.expect("fonts were just created");
        // Measure every segment with its font.
        let dc = GetDC(Some(hwnd));
        let mut lines = Vec::new();
        let mut width = 0;
        let mut line_h = 0;
        for line in logic::layout(s.style, &s.values) {
            let mut x = 0;
            let mut out = Vec::new();
            for seg in line {
                let f = if seg.role == Role::Label { regular } else { bold };
                let old = SelectObject(dc, HGDIOBJ(f.0));
                let mut sz = SIZE::default();
                let _ = GetTextExtentPoint32W(dc, &wide(&seg.text), &mut sz);
                SelectObject(dc, old);
                line_h = line_h.max(sz.cy);
                out.push((seg, x));
                x += sz.cx;
            }
            width = width.max(x);
            lines.push(out);
        }
        ReleaseDC(Some(hwnd), dc);
        let pad = px(8);
        let gap = px(2);
        let n = lines.len() as i32;
        let size = (width + 2 * pad, n * line_h + (n - 1).max(0) * gap + 2 * pad);
        l.drawn = Some(Drawn {
            lines,
            line_h: line_h + gap,
            pad,
            style: s.style,
        });
        let (x, y) = logic::place(s.corner, mon.rect, size, px(MARGIN));
        // Only the HUD's own window moves, without activation, and only when its place changed.
        let place = (x, y, size.0, size.1);
        if l.placed != Some(place) || !IsWindowVisible(hwnd).as_bool() {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, size.0, size.1, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            l.placed = Some(place);
        }
        if size != l.size {
            l.size = size;
            let r = px(8);
            let rgn = CreateRoundRectRgn(0, 0, size.0 + 1, size.1 + 1, r, r);
            SetWindowRgn(hwnd, Some(rgn), true); // the system owns the region from here
        }
        let stats = l.stats.clone();
        drop(guard);
        let _ = InvalidateRect(Some(hwnd), None, false);
        let _ = UpdateWindow(hwnd);
        stats.updates.fetch_add(1, Ordering::AcqRel);
    });
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    LOCAL.with(|cell| {
        let guard = cell.borrow();
        let Some(l) = guard.as_ref() else { return };
        if let (Some(d), Some((_, regular, bold))) = (&l.drawn, l.fonts) {
            draw(hdc, l.size, d, regular, bold);
        }
        l.stats.paints.fetch_add(1, Ordering::AcqRel);
        l.stats.cpu_100ns.store(thread_cpu_100ns(), Ordering::Release);
    });
    let _ = EndPaint(hwnd, &ps);
}

/// Double-buffered: everything is drawn into a memory bitmap, then copied once (no flicker).
unsafe fn draw(hdc: HDC, size: (i32, i32), d: &Drawn, regular: HFONT, bold: HFONT) {
    let mem = CreateCompatibleDC(Some(hdc));
    let bmp = CreateCompatibleBitmap(hdc, size.0, size.1);
    let old_bmp = SelectObject(mem, HGDIOBJ(bmp.0));
    let brush = CreateSolidBrush(background(d.style));
    FillRect(
        mem,
        &RECT {
            left: 0,
            top: 0,
            right: size.0,
            bottom: size.1,
        },
        brush,
    );
    let _ = DeleteObject(HGDIOBJ(brush.0));
    SetBkMode(mem, TRANSPARENT);
    let old_font = SelectObject(mem, HGDIOBJ(regular.0));
    for (i, line) in d.lines.iter().enumerate() {
        let y = d.pad + i as i32 * d.line_h;
        for (seg, x) in line {
            let f = if seg.role == Role::Label { regular } else { bold };
            SelectObject(mem, HGDIOBJ(f.0));
            SetTextColor(mem, colour(d.style, seg.role));
            let _ = TextOutW(mem, d.pad + x, y, &wide(&seg.text));
        }
    }
    let _ = BitBlt(hdc, 0, 0, size.0, size.1, Some(mem), 0, 0, SRCCOPY);
    SelectObject(mem, old_font);
    SelectObject(mem, old_bmp);
    let _ = DeleteObject(HGDIOBJ(bmp.0));
    let _ = DeleteDC(mem);
}

fn thread_cpu_100ns() -> u64 {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the current thread's pseudo-handle and valid out pointers.
    if unsafe { GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u) }.is_err() {
        return 0;
    }
    let ft = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    ft(k) + ft(u)
}

fn monitor_info(m: HMONITOR) -> Option<Monitor> {
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: valid monitor handle and out pointers.
    unsafe {
        if !GetMonitorInfoW(m, &mut mi).as_bool() {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = mi.rcMonitor;
        Some(Monitor {
            rect: (r.left, r.top, r.right, r.bottom),
            dpi: dx,
        })
    }
}

/// The monitor of the foreground window when it belongs to `pid` (the game is in front);
/// otherwise None, so the HUD hides while the player is elsewhere. Window-manager queries only.
pub fn game_monitor(pid: u32) -> Option<Monitor> {
    // SAFETY: plain window-manager queries.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut owner));
        if owner != pid || pid == 0 {
            return None;
        }
        monitor_info(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST))
    }
}

/// The primary monitor (tests, and a fallback).
pub fn primary_monitor() -> Option<Monitor> {
    // SAFETY: plain query.
    monitor_info(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_EXSTYLE};

    fn private_bytes() -> usize {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        // SAFETY: own process, correctly sized struct.
        unsafe {
            let _ = GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            );
        }
        c.PrivateUsage
    }

    /// A plain visible window brought to the front, standing in for a game.
    fn stand_in_game() -> HWND {
        use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, WS_OVERLAPPEDWINDOW, WS_VISIBLE};
        // SAFETY: a window of the built-in STATIC class owned by this test.
        unsafe {
            let h = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("OTX.GNG HUD test game"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                640,
                360,
                None,
                None,
                None,
                None,
            )
            .expect("stand-in window");
            let _ = SetForegroundWindow(h);
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(GetForegroundWindow(), h, "the stand-in game couldn't come to the front");
            h
        }
    }

    fn wait_for(hud: &Hud, updates: u64) {
        let t0 = Instant::now();
        while hud.updates() < updates && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(hud.updates() >= updates, "the HUD didn't draw");
    }

    fn values(i: u32) -> Values {
        Values {
            fps: Some(140.0 + i as f64),
            low1_fps: Some(97.0),
            frame_ms: Some(7.1),
            cpu_pct: Some(30.0 + (i % 7) as f32),
            gpu_pct: Some(90.0),
            gpu_temp_c: Some(70.0),
            ping_ms: Some(28.0),
            ping_is_hop: false,
        }
    }

    /// Step 13 "Done when": the foreground window doesn't change when the HUD appears or updates;
    /// the HUD costs at most 10 MB and 0.5 % of one core (2 paints a second at most). It only
    /// shows a click-through window for a moment; nothing on the system changes.
    #[test]
    fn never_takes_focus_and_stays_light() {
        // Like the app (per-monitor aware), so monitor rectangles and DPI agree.
        // SAFETY: sets this test process's own DPI awareness.
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mon = primary_monitor().expect("a primary monitor");
        // SAFETY: plain query.
        let fg = || unsafe { GetForegroundWindow() }.0 as isize;
        // In CI, a normal window of our own stands in for the game, so the comparison can't pass
        // only because nothing was in front. Locally, whatever is in front (the terminal) is used.
        let _game = std::env::var_os("CI").map(|_| stand_in_game());
        let before = fg();
        if before == 0 {
            eprintln!("warning: no foreground window; the focus check is weak on this machine");
        }
        let mem0 = private_bytes();
        let hud = Hud::start_paced(Duration::ZERO).expect("HUD window");
        // SAFETY: plain query of our own window.
        let ex = unsafe { GetWindowLongPtrW(HWND(hud.hwnd() as _), GWL_EXSTYLE) } as u32;
        for flag in [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_TOPMOST, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE] {
            assert_ne!(ex & flag.0, 0, "missing extended style {flag:?}");
        }
        let styles = [(Style::Minimal, Corner::TopLeft), (Style::Neon, Corner::BottomRight)];
        let n = 120u32;
        let cpu0 = hud.thread_cpu();
        for i in 0..n {
            let (style, corner) = styles[(i / 60) as usize];
            hud.update(values(i), style, corner, Some(mon));
            wait_for(&hud, u64::from(i) + 1);
            assert_eq!(fg(), before, "the foreground window changed after update {i}");
            assert_ne!(fg(), hud.hwnd(), "the HUD became the foreground window");
        }
        // SAFETY: plain query.
        assert!(unsafe { IsWindowVisible(HWND(hud.hwnd() as _)) }.as_bool());
        // All the thread's CPU time (Windows' extra repaints included), per update drawn.
        let per_paint = (hud.thread_cpu() - cpu0) / n;
        let share = per_paint.as_secs_f64() * 2.0; // two updates per second at most
        let mem = private_bytes().saturating_sub(mem0);
        println!(
            "per paint {per_paint:?} → {:.3} % of one core; memory +{} KB",
            share * 100.0,
            mem / 1024
        );
        assert!(share <= 0.005, "HUD uses {:.3} % of one core", share * 100.0);
        assert!(mem <= 10 * 1024 * 1024, "HUD uses {} MB", mem / 1024 / 1024);
        hud.hide();
        std::thread::sleep(Duration::from_millis(50));
        // SAFETY: plain query.
        assert!(!unsafe { IsWindowVisible(HWND(hud.hwnd() as _)) }.as_bool());
        assert_eq!(fg(), before);
    }

    #[test]
    fn updates_wait_for_the_limit() {
        let mon = primary_monitor().expect("a primary monitor");
        let hud = Hud::start().expect("HUD window");
        hud.update(values(0), Style::Minimal, Corner::TopRight, Some(mon));
        wait_for(&hud, 1);
        let t = Instant::now();
        for i in 1..10 {
            hud.update(values(i), Style::Minimal, Corner::TopRight, Some(mon));
        }
        wait_for(&hud, 2);
        assert!(
            t.elapsed() >= Duration::from_millis(400),
            "second paint came after {:?}",
            t.elapsed()
        );
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(hud.updates(), 2, "nine quick updates are drawn once");
    }
}
