//! Ambilight: every LED takes the color of the piece of screen edge next to it, in real time.
//!
//! The LEDs of a device are taken as one loop around the monitor, starting at the bottom left
//! and going clockwise (up the left side first). `Layout` moves the start or turns it around.

mod wayland;
mod x11;

use std::time::Duration;

/// Time between two frames.
pub const FRAME: Duration = Duration::from_millis(50);
/// Lines read from the screen per frame.
pub(crate) const ROWS: u32 = 54;
/// Points kept of each of those lines.
pub(crate) const COLUMNS: u32 = 96;
/// How far from its place on the edge a LED looks, as a part of the screen's shorter side.
const REACH: f32 = 0.12;
/// How much of the way to the new color each frame goes, to avoid flicker.
const SMOOTHING: f32 = 0.5;

/// The monitor to follow, in desktop coordinates.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// How the strip is mounted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Layout {
    /// LEDs between the bottom left corner and the strip's first one.
    pub offset: u16,
    pub reverse: bool,
}

/// A small copy of the screen, `COLUMNS` by `ROWS`.
pub struct Picture {
    pub pixels: Vec<[u8; 3]>,
}

impl Picture {
    fn at(&self, x: u32, y: u32) -> [u8; 3] {
        self.pixels.get((y * COLUMNS + x) as usize).copied().unwrap_or_default()
    }
}

/// Where to read the line number `row` of the small picture, on a screen `height` tall.
pub(crate) fn source_row(row: u32, height: u32) -> u32 {
    (row * 2 + 1) * height / (ROWS * 2)
}

/// Picks `COLUMNS` points out of a line of 4-byte pixels.
pub(crate) fn sample_line(line: &[u8], width: u32, blue_first: bool, into: &mut Vec<[u8; 3]>) {
    for column in 0..COLUMNS {
        let at = ((column * 2 + 1) * width / (COLUMNS * 2)) as usize * 4;
        let [a, b, c] = line.get(at..at + 3).map_or([0; 3], |p| [p[0], p[1], p[2]]);
        into.push(if blue_first { [c, b, a] } else { [a, b, c] });
    }
}

/// The point of the screen's edge `distance` pixels along the loop.
fn edge_point(distance: f32, width: f32, height: f32) -> (f32, f32) {
    let d = distance.rem_euclid(2. * (width + height));
    if d < height {
        (0., height - d)
    } else if d < height + width {
        (d - height, 0.)
    } else if d < 2. * height + width {
        (width, d - height - width)
    } else {
        (width - (d - 2. * height - width), height)
    }
}

/// The colors of `count` LEDs for this picture of a `width` by `height` screen.
pub fn colors(picture: &Picture, count: usize, layout: Layout, width: u32, height: u32) -> Vec<[u8; 3]> {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let reach = width.min(height) * REACH;
    let (cell_w, cell_h) = (width / COLUMNS as f32, height / ROWS as f32);
    // Cells whose center is within reach, at least the one the point is in.
    let span = |center: f32, cell: f32, cells: u32| {
        let first = (((center - reach) / cell).floor().max(0.) as u32).min(cells - 1);
        let last = (((center + reach) / cell).ceil().max(0.) as u32).clamp(first + 1, cells);
        first..last
    };
    (0..count)
        .map(|led| {
            let place = (led + usize::from(layout.offset)) % count;
            let part = (place as f32 + 0.5) / count as f32;
            let part = if layout.reverse { 1. - part } else { part };
            let (x, y) = edge_point(part * 2. * (width + height), width, height);
            let (mut sum, mut n) = ([0u32; 3], 0);
            for row in span(y, cell_h, ROWS) {
                for column in span(x, cell_w, COLUMNS) {
                    for (sum, value) in sum.iter_mut().zip(picture.at(column, row)) {
                        *sum += u32::from(value);
                    }
                    n += 1;
                }
            }
            sum.map(|total| (total / n.max(1)) as u8)
        })
        .collect()
}

/// Average color around the point (x, y), both from 0 to 1.
pub fn at_point(picture: &Picture, x: f32, y: f32) -> [u8; 3] {
    let (cx, cy) = ((x * COLUMNS as f32) as i32, (y * ROWS as f32) as i32);
    let (mut sum, mut n) = ([0u32; 3], 0);
    for row in (cy - 4).max(0)..(cy + 5).min(ROWS as i32) {
        for column in (cx - 4).max(0)..(cx + 5).min(COLUMNS as i32) {
            for (sum, value) in sum.iter_mut().zip(picture.at(column as u32, row as u32)) {
                *sum += u32::from(value);
            }
            n += 1;
        }
    }
    sum.map(|total| (total / n.max(1)) as u8)
}

/// Moves `shown` part of the way to `target`.
pub fn smooth(shown: &mut Vec<[u8; 3]>, target: &[[u8; 3]]) {
    if shown.len() != target.len() {
        *shown = target.to_vec();
        return;
    }
    for (shown, target) in shown.iter_mut().zip(target) {
        for (now, &wanted) in shown.iter_mut().zip(target) {
            let step = (f32::from(wanted) - f32::from(*now)) * SMOOTHING;
            // Rounded away from zero, so it arrives.
            let step = if step > 0. { step.ceil() } else { step.floor() };
            *now = (f32::from(*now) + step) as u8;
        }
    }
}

/// Reads the screen. Stays connected between frames.
pub enum Capture {
    X11(x11::Capture),
    Wayland(Box<wayland::Capture>),
}

impl Capture {
    pub fn open(monitor: &Monitor) -> Result<Self, String> {
        // Under Wayland, X11 capture through XWayland only sees black.
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
            wayland::Capture::open(monitor).map(|capture| Capture::Wayland(Box::new(capture)))
        } else {
            x11::Capture::open(monitor).map(Capture::X11)
        }
    }

    pub fn grab(&mut self) -> Result<Picture, String> {
        match self {
            Capture::X11(capture) => capture.grab(),
            Capture::Wayland(capture) => capture.grab(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Left half red, right half blue.
    fn halves() -> Picture {
        let pixel = |i: u32| if i % COLUMNS < COLUMNS / 2 { [255, 0, 0] } else { [0, 0, 255] };
        Picture { pixels: (0..COLUMNS * ROWS).map(pixel).collect() }
    }

    #[test]
    fn leds_follow_their_side_of_the_screen() {
        let found = colors(&halves(), 32, Layout::default(), 1920, 1080);
        // The loop starts up the left side and comes down the right one.
        assert_eq!(found[1], [255, 0, 0]);
        assert_eq!(found[17], [0, 0, 255]);
        let turned = colors(&halves(), 32, Layout { offset: 0, reverse: true }, 1920, 1080);
        assert_eq!(turned[1], found[30]);
    }

    #[test]
    fn offset_shifts_the_strip() {
        let plain = colors(&halves(), 30, Layout::default(), 1920, 1080);
        let shifted = colors(&halves(), 30, Layout { offset: 7, reverse: false }, 1920, 1080);
        assert_eq!(shifted[0], plain[7]);
    }

    #[test]
    fn one_led_and_no_led_work() {
        assert_eq!(colors(&halves(), 1, Layout::default(), 1920, 1080).len(), 1);
        assert!(colors(&halves(), 0, Layout::default(), 1920, 1080).is_empty());
    }

    #[test]
    fn smoothing_arrives_at_the_target() {
        let mut shown = vec![[0, 255, 10]];
        for _ in 0..12 {
            smooth(&mut shown, &[[255, 0, 10]]);
        }
        assert_eq!(shown, vec![[255, 0, 10]]);
    }

    #[test]
    fn lines_are_read_in_either_byte_order() {
        let line = [1, 2, 3, 0].repeat(200);
        let mut out = Vec::new();
        sample_line(&line, 200, true, &mut out);
        assert_eq!((out.len(), out[0]), (COLUMNS as usize, [3, 2, 1]));
    }
}
