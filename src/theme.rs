//! Colors and sizes shared by every view.

use std::sync::{
    PoisonError, RwLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use crate::types::{CustomTheme, ThemeColors as Colors, ThemeHex as Hex};

/// Which palette the colors below come from. Set once per frame by the root view.
static LIGHT: AtomicBool = AtomicBool::new(false);

/// The theme file in use, over the built-in look.
static CUSTOM: RwLock<Option<CustomTheme>> = RwLock::new(None);

pub fn set_light(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

pub fn set_custom(theme: Option<CustomTheme>) {
    *CUSTOM.write().unwrap_or_else(PoisonError::into_inner) = theme;
}

/// The theme in use, or the built-in values.
pub fn custom() -> CustomTheme {
    CUSTOM.read().unwrap_or_else(PoisonError::into_inner).unwrap_or_default()
}

fn pick(replaced: fn(&Colors) -> Option<Hex>, dark: u32, light: u32) -> u32 {
    let is_light = LIGHT.load(Ordering::Relaxed);
    let theme = custom();
    let colors = if is_light { theme.light } else { theme.colors };
    replaced(&colors).map_or(if is_light { light } else { dark }, |color| color.0)
}

pub fn bg() -> u32 {
    pick(|c| c.background, 0x0b1016, 0xf3f5f8)
}
pub fn card() -> u32 {
    pick(|c| c.card, 0x111922, 0xffffff)
}
pub fn raised() -> u32 {
    pick(|c| c.raised, 0x182430, 0xe8edf3)
}
pub fn line() -> u32 {
    pick(|c| c.line, 0x22313f, 0xd8dfe7)
}
pub fn fg() -> u32 {
    pick(|c| c.text, 0xe8eef4, 0x121a22)
}
pub fn muted() -> u32 {
    pick(|c| c.muted, 0x93a4b5, 0x5b6978)
}

pub fn accent() -> u32 {
    pick(|c| c.accent, 0x4cb8f5, 0x0a84d6)
}
pub fn accent_hover() -> u32 {
    pick(|c| c.accent_hover, 0x6cc6f8, 0x2a98e4)
}
/// Text on top of `accent()`.
pub fn accent_fg() -> u32 {
    pick(|c| c.accent_text, 0x06121c, 0xffffff)
}
/// A faint accent tint for selected chips.
pub fn accent_soft() -> u32 {
    pick(|c| c.accent_soft, 0x12303f, 0xdcecf8)
}
pub fn green() -> u32 {
    pick(|c| c.green, 0x22c55e, 0x16a34a)
}
pub fn amber() -> u32 {
    pick(|c| c.amber, 0xf5a623, 0xd97706)
}
pub fn red() -> u32 {
    pick(|c| c.red, 0xef4444, 0xdc2626)
}

/// The red of the Stop and Uninstall buttons: border, fill, fill when hovered, and error text.
pub fn red_border() -> u32 {
    pick(|c| c.red_border, 0x5a2630, 0xf0b4bb)
}
pub fn red_bg() -> u32 {
    pick(|c| c.red_bg, 0x1a1118, 0xfdeff1)
}
pub fn red_bg_hover() -> u32 {
    pick(|c| c.red_bg_hover, 0x2a1620, 0xfadadf)
}
pub fn red_text() -> u32 {
    pick(|c| c.red_text, 0xf87171, 0xdc2626)
}
/// The blue tint at the top of the app background.
pub fn glow() -> u32 {
    pick(|c| c.glow, 0x12232f, 0xd9e9f5)
}

pub fn details_width() -> f32 {
    custom().sizes.details_width
}

/// Width of the navigation column of the current layout. Set once per frame.
static NAV_WIDTH: AtomicU32 = AtomicU32::new(0);

pub fn set_nav_width(width: f32) {
    NAV_WIDTH.store(width as u32, Ordering::Relaxed);
}

pub fn nav_width() -> f32 {
    NAV_WIDTH.load(Ordering::Relaxed) as f32
}
/// Horizontal and vertical padding of a page.
pub const PAGE_PAD: f32 = 32.;
pub const GAP: f32 = 16.;
