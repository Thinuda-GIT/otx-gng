//! `otx-testgame` — a tiny "game" for OTX.GNG tests (MASTER_PROMPT Part 7).
//!
//! Direct3D 11 on the WARP software rasterizer (works on CI runners without a GPU), a flip-model
//! swap chain, and flags:
//!   --fps N            frame cap (default 60; 0 = uncapped)
//!   --hitch-every S    a deliberate hitch every S seconds (default 0 = none)
//!   --hitch-ms M       hitch length in ms (default 100)
//!   --duration S       exit after S seconds (default 10)
//!   --fullscreen       borderless window covering the primary monitor
//! The window is topmost: an occluded flip-model window is throttled by Windows (Present returns
//! DXGI_STATUS_OCCLUDED and stalls), which would break the frame cap.
//! Prints one JSON line when it exits: frames presented, hitches, occluded presents (each can stall,
//! so a run with occluded > 0 is not a fair cap test), measured average FPS.

#![cfg_attr(not(test), windows_subsystem = "console")]

use std::time::{Duration, Instant};
use windows::core::{w, Interface, HRESULT};

/// DXGI_STATUS_OCCLUDED (dxgi.h): the window is not visible, so Present may be throttled.
const DXGI_STATUS_OCCLUDED: HRESULT = HRESULT(0x087A_0001);
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, TIMER_ALL_ACCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetSystemMetrics, PeekMessageW, PostQuitMessage, RegisterClassW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_DESTROY, WM_QUIT, WNDCLASSW,
    WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

#[derive(Debug, Clone, PartialEq)]
struct Args {
    fps: u32,
    hitch_every: f64,
    hitch_ms: u64,
    duration: f64,
    fullscreen: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        fps: 60,
        hitch_every: 0.0,
        hitch_ms: 100,
        duration: 10.0,
        fullscreen: false,
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let mut val = |name: &str| {
            it.next()
                .ok_or(format!("{name} needs a value"))?
                .parse::<f64>()
                .map_err(|e| format!("{name}: {e}"))
        };
        match k.as_str() {
            "--fps" => a.fps = val("--fps")? as u32,
            "--hitch-every" => a.hitch_every = val("--hitch-every")?,
            "--hitch-ms" => a.hitch_ms = val("--hitch-ms")? as u64,
            "--duration" => a.duration = val("--duration")?,
            "--fullscreen" => a.fullscreen = true,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(a)
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        // SAFETY: called on the window's own thread.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: default handling for every other message.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Sleeps until `deadline`: a high-resolution waitable timer (per process; the system timer
/// resolution is not changed), then a short spin for the last fraction of a millisecond.
fn wait_until(timer: HANDLE, deadline: Instant) {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let left = deadline - now;
        if left > Duration::from_micros(1500) {
            // Relative due time in 100 ns units (negative = relative).
            let due = -(((left - Duration::from_millis(1)).as_nanos() / 100) as i64);
            // SAFETY: `timer` is a valid waitable timer owned by this thread.
            unsafe {
                if SetWaitableTimer(timer, &due, 0, None, None, false).is_ok() {
                    WaitForSingleObject(timer, INFINITE);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        } else {
            std::hint::spin_loop();
        }
    }
}

fn main() -> windows::core::Result<()> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("otx-testgame: {e}");
            std::process::exit(2);
        }
    };
    // SAFETY: standard Win32 window + D3D11 setup; every out pointer is valid for its call.
    unsafe {
        let inst = GetModuleHandleW(None)?;
        let class = w!("OtxTestGame");
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let (style, x, y, wdt, hgt) = if args.fullscreen {
            (
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            )
        } else {
            (WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 640, 360)
        };
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            class,
            w!("OTX.GNG test game"),
            style,
            x,
            y,
            wdt,
            hgt,
            None,
            None,
            Some(inst.into()),
            None,
        )?;
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut device: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            None::<&IDXGIAdapter>,
            D3D_DRIVER_TYPE_WARP,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
        let (device, ctx) = (device.expect("device"), ctx.expect("context"));
        let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        let swap: IDXGISwapChain1 = factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;
        let back: ID3D11Texture2D = swap.GetBuffer(0)?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
        let rtv = rtv.expect("render target");

        let timer = CreateWaitableTimerExW(
            None,
            windows::core::PCWSTR::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS.0,
        )?;
        let start = Instant::now();
        let frame = (args.fps > 0).then(|| Duration::from_secs_f64(1.0 / args.fps as f64));
        let mut next = start;
        let mut next_hitch = (args.hitch_every > 0.0).then(|| start + Duration::from_secs_f64(args.hitch_every));
        let (mut frames, mut hitches, mut occluded) = (0u64, 0u32, 0u32);
        let mut msg = MSG::default();
        'run: while start.elapsed().as_secs_f64() < args.duration {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let t = start.elapsed().as_secs_f32();
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.ClearRenderTargetView(&rtv, &[0.1, 0.5 + 0.4 * t.sin(), 0.4, 1.0]);
            let hr = swap.Present(0, DXGI_PRESENT(0));
            if hr == DXGI_STATUS_OCCLUDED {
                occluded += 1;
            }
            hr.ok()?;
            frames += 1;
            if let Some(h) = next_hitch {
                if Instant::now() >= h {
                    std::thread::sleep(Duration::from_millis(args.hitch_ms));
                    hitches += 1;
                    next_hitch = Some(h + Duration::from_secs_f64(args.hitch_every));
                    next = Instant::now(); // a hitch delays the next frame, it does not cause a catch-up burst
                }
            }
            if let Some(f) = frame {
                next += f;
                wait_until(timer, next);
            }
        }
        let secs = start.elapsed().as_secs_f64();
        println!(
            "{{\"frames\":{frames},\"hitches\":{hitches},\"occluded\":{occluded},\"seconds\":{secs:.3},\"avgFps\":{:.2},\"pid\":{}}}",
            frames as f64 / secs,
            std::process::id()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn flags_parse() {
        let a = parse(&s(&[
            "--fps",
            "144",
            "--hitch-every",
            "2.5",
            "--hitch-ms",
            "80",
            "--duration",
            "5",
            "--fullscreen",
        ]))
        .unwrap();
        assert_eq!(
            a,
            Args {
                fps: 144,
                hitch_every: 2.5,
                hitch_ms: 80,
                duration: 5.0,
                fullscreen: true
            }
        );
        assert!(parse(&s(&["--fps"])).is_err());
        assert!(parse(&s(&["--nope"])).is_err());
        assert_eq!(parse(&[]).unwrap().fps, 60);
    }
}
