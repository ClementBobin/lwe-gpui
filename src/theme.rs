//! Colors and sizes shared by every view.

pub const BG: u32 = 0x0b1016;
pub const CARD: u32 = 0x111922;
pub const RAISED: u32 = 0x182430;
pub const LINE: u32 = 0x1f2d3b;
pub const FG: u32 = 0xe8eef4;
pub const MUTED: u32 = 0x8a9bab;

pub const ACCENT: u32 = 0x4cb8f5;
pub const ACCENT_HOVER: u32 = 0x6cc6f8;
/// Text on top of `ACCENT`.
pub const ACCENT_FG: u32 = 0x06121c;
/// A faint accent tint for selected chips.
pub const ACCENT_SOFT: u32 = 0x12303f;
pub const GREEN: u32 = 0x22c55e;
pub const AMBER: u32 = 0xf5a623;
pub const RED: u32 = 0xef4444;

pub const SIDEBAR_WIDTH: f32 = 48.;
pub const DETAILS_WIDTH: f32 = 320.;
/// Horizontal and vertical padding of a page.
pub const PAGE_PAD: f32 = 32.;
/// Smallest width of a wallpaper card; columns are added while this fits.
pub const MIN_CELL: f32 = 190.;
pub const GAP: f32 = 16.;
/// Fixed card size of the Workshop grid.
pub const CELL: f32 = 200.;
