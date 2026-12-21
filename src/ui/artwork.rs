use std::path::Path;

use gpui::{AnyElement, ObjectFit, StyledImage, div, hsla, img, linear_color_stop, linear_gradient, prelude::*};

use crate::types::Wallpaper;

/// An image file, or a gradient (colored by `seed`) when there is none.
pub fn picture(path: Option<&Path>, seed: usize, animate: bool) -> AnyElement {
    match path {
        Some(path) => {
            let image = img(path.to_path_buf()).size_full().object_fit(ObjectFit::Cover);
            // The id matters: gpui only advances the frames of an animated image (GIF) when
            // the image has an element id to keep its frame counter under, so without one the
            // first frame stays. Only the images being painted animate, so cards scrolled out
            // of view cost nothing.
            if animate { image.id(("preview", seed)).into_any_element() } else { image.into_any_element() }
        }
        None => {
            let hue = (seed as f32 * 0.137).fract();
            div()
                .size_full()
                .bg(linear_gradient(
                    145.,
                    linear_color_stop(hsla(hue, 0.7, 0.5, 1.), 0.),
                    linear_color_stop(hsla((hue + 0.25).fract(), 0.6, 0.18, 1.), 1.),
                ))
                .into_any_element()
        }
    }
}

/// The wallpaper's preview image, or a gradient when it has none.
pub fn artwork(wallpaper: &Wallpaper, index: usize, animate: bool) -> AnyElement {
    picture(wallpaper.preview.as_deref(), index, animate)
}
