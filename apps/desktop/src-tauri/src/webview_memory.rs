//! WebView2 memory target (MASTER_PROMPT Step 2): "Low" while the window is hidden or minimized,
//! "Normal" when it is visible again.
//!
//! `ICoreWebView2_19::MemoryUsageTargetLevel` needs WebView2 runtime 114 or newer. On an older
//! runtime the interface cast fails and nothing happens (guarded, never an error).
//! Source: https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows_core_wv2::Interface;

pub fn set_low(w: &tauri::WebviewWindow, low: bool) {
    let _ = w.with_webview(move |pw| {
        // SAFETY: COM calls on the WebView2 controller on the UI thread that owns it (with_webview
        // runs the closure there).
        unsafe {
            let Ok(core) = pw.controller().CoreWebView2() else { return };
            let Ok(v19) = core.cast::<ICoreWebView2_19>() else {
                tracing::debug!("WebView2 runtime has no memory target (needs 114+); skipped");
                return;
            };
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = v19.SetMemoryUsageTargetLevel(level);
        }
    });
}
