//! Finds the connected monitors the same way `linux-wallpaperengine` does:
//!
//! * Wayland: `wl_output` + `xdg-output-unstable-v1` (names, logical position and size).
//! * X11: the RandR extension (the names `--screen-root` expects, such as `DP-2`).
//! * Otherwise: the `wlr-randr` / `xrandr` command-line tools.
//!
//! The session type decides which backend goes first, because under Wayland the XWayland
//! outputs (`XWAYLAND0`) are not the names the renderer wants.

mod cli;
mod wayland;
mod x11;

use crate::types::Display;

/// Returns the monitors and whether they were really detected.
/// When detection fails, one placeholder monitor is returned (never an empty list).
pub fn detect() -> (Vec<Display>, bool) {
    match detect_real().filter(|found| !found.is_empty()) {
        Some(found) => (found, true),
        None => (
            vec![Display { name: "DP-1".into(), width: 1920, height: 1080, x: 0, y: 0, primary: true }],
            false,
        ),
    }
}

/// "WAYLAND", "X11" or "NO DISPLAY", for the badge of the Displays page.
pub fn session_name(detected: bool) -> &'static str {
    if !detected {
        "NO DISPLAY"
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
        "WAYLAND"
    } else {
        "X11"
    }
}

fn detect_real() -> Option<Vec<Display>> {
    let wayland_session = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let native = if wayland_session {
        wayland::detect().or_else(x11::detect)
    } else {
        x11::detect().or_else(wayland::detect)
    };
    native.filter(|found| !found.is_empty()).or_else(cli::detect)
}
