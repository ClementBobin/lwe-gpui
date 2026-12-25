//! The still of the old wallpaper. A renderer started for a playlist with transitions is told
//! to save one frame (`--screenshot`) a few frames after it starts. The file also tells that a
//! new renderer has drawn something.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::RenderImage;

/// Where the renderer called `key` saves its frame.
pub(crate) fn frame_path(key: &str) -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(crate::config::cache_dir, |dir| PathBuf::from(dir).join("lwe-gpui"));
    let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    base.join(format!("frame-{name}.png"))
}

/// Reads a saved frame. `None` while it is missing or only partly written.
pub(super) fn load(path: &Path) -> Option<Arc<RenderImage>> {
    let mut pixels = image::open(path).ok()?.into_rgba8();
    // GPUI wants BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}
