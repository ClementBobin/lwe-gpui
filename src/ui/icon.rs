use gpui::{Svg, prelude::*, px, rgb, svg};

/// One of the embedded icons (see `assets.rs`), `size` px wide, in the given color.
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}
