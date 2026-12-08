// Hides the extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Release builds ignore WebView2 settings from the environment (for example a remote-debugging
    // port another program set for this user), so nothing outside the app can script its webview.
    // Done first, before any other thread exists.
    #[cfg(not(debug_assertions))]
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("WEBVIEW2_") {
            std::env::remove_var(&key);
        }
    }
    otx_gng_lib::run();
}
