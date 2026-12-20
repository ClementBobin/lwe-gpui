//! X11 monitors through the RandR extension (1.2 outputs and CRTCs).

use x11rb::{
    connection::Connection,
    protocol::randr::{self, ConnectionExt as _},
    rust_connection::RustConnection,
};

use crate::types::Display;

pub fn detect() -> Option<Vec<Display>> {
    let (conn, screen_num) = RustConnection::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;

    let resources = conn.randr_get_screen_resources_current(root).ok()?.reply().ok()?;
    let primary = conn.randr_get_output_primary(root).ok()?.reply().ok()?.output;

    let mut found = Vec::new();
    for output in resources.outputs.iter().copied() {
        let info = conn.randr_get_output_info(output, resources.config_timestamp).ok()?.reply().ok()?;
        // Skip unplugged outputs and outputs that are connected but switched off (no CRTC).
        if info.connection != randr::Connection::CONNECTED || info.crtc == 0 {
            continue;
        }
        let crtc = conn.randr_get_crtc_info(info.crtc, resources.config_timestamp).ok()?.reply().ok()?;
        if crtc.width == 0 || crtc.height == 0 {
            continue;
        }
        found.push(Display {
            name: String::from_utf8_lossy(&info.name).into_owned(),
            width: crtc.width as u32,
            height: crtc.height as u32,
            x: crtc.x as i32,
            y: crtc.y as i32,
            primary: output == primary,
        });
    }

    // No primary set (common on some setups): the first output plays that role.
    if !found.is_empty() && !found.iter().any(|d| d.primary) {
        found[0].primary = true;
    }
    Some(found)
}
