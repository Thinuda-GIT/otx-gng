//! Mini HUD (MASTER_PROMPT Step 13): an optional external overlay owned by OTX.GNG.
//!
//! A plain Win32 window drawn with GDI (no second WebView): topmost, click-through and never
//! activated (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW |
//! WS_EX_NOACTIVATE`). It never injects, hooks, reads game memory or captures the game's image:
//! it is a separate window that sits above windowed and borderless games. Exclusive fullscreen
//! hides it (Windows gives that game the whole display). It only ever moves its own window, so
//! the game's focus and z-order stay as they are.
//!
//! `logic` is pure (layout, placement, pacing) and tested everywhere; `win` owns the window.

pub mod logic;
#[cfg(windows)]
mod win;

pub use logic::{Corner, Style, Values};
#[cfg(windows)]
pub use win::{game_monitor, primary_monitor, Hud, Monitor};
