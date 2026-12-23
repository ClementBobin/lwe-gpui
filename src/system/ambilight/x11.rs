//! Screen capture on X11: a few single lines of the root window per frame.

use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder},
    rust_connection::RustConnection,
};

use super::{Monitor, Picture, ROWS, sample_line, source_row};

pub struct Capture {
    conn: RustConnection,
    root: u32,
    monitor: Monitor,
    blue_first: bool,
}

impl Capture {
    pub fn open(monitor: &Monitor) -> Result<Self, String> {
        let (conn, screen) = RustConnection::connect(None).map_err(|error| format!("cannot reach X11: {error}"))?;
        let setup = conn.setup();
        let root = setup.roots.get(screen).ok_or("no X11 screen")?.root;
        let blue_first = setup.image_byte_order == ImageOrder::LSB_FIRST;
        Ok(Self { conn, root, monitor: monitor.clone(), blue_first })
    }

    pub fn grab(&mut self) -> Result<Picture, String> {
        let Monitor { x, y, width, height, .. } = self.monitor;
        let failed = |error: String| format!("cannot read the screen: {error}");
        // All lines are asked for first, then read, so they travel together.
        let asked: Vec<_> = (0..ROWS)
            .map(|row| {
                let line = y + source_row(row, height) as i32;
                self.conn.get_image(ImageFormat::Z_PIXMAP, self.root, x as i16, line as i16, width as u16, 1, !0)
            })
            .collect::<Result<_, _>>()
            .map_err(|error| failed(error.to_string()))?;
        let mut pixels = Vec::new();
        for cookie in asked {
            let reply = cookie.reply().map_err(|error| failed(error.to_string()))?;
            if reply.data.len() < width as usize * 4 {
                return Err(failed("only 24 or 32 bit screens are supported".into()));
            }
            sample_line(&reply.data, width, self.blue_first, &mut pixels);
        }
        Ok(Picture { pixels })
    }
}
