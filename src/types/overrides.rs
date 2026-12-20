use serde::{Deserialize, Serialize};

use crate::types::Scaling;

/// Settings of one wallpaper that replace the global ones. `None` means "use the global setting".
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperOverride {
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    /// Audio reactive effects.
    pub reactive: Option<bool>,
    pub scaling: Option<Scaling>,
    pub disable_mouse: Option<bool>,
    pub disable_parallax: Option<bool>,
}

impl WallpaperOverride {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
