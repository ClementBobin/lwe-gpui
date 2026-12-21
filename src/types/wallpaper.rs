use std::path::PathBuf;

use crate::types::AgeRating;

#[derive(Clone)]
pub struct Wallpaper {
    pub title: String,
    /// Lowercase project type: "scene", "video", "web"...
    pub kind: String,
    pub tags: String,
    /// From `contentrating` in project.json; Everyone when it is missing.
    pub rating: AgeRating,
    /// From project.json; "Workshop" for Workshop items without one.
    pub author: String,
    /// Folder handed to linux-wallpaperengine; `None` for placeholders.
    pub dir: Option<PathBuf>,
    pub preview: Option<PathBuf>,
}

impl Wallpaper {
    /// The tags one by one, as written.
    pub fn tag_list(&self) -> Vec<String> {
        self.tags.split(',').map(str::trim).filter(|tag| !tag.is_empty()).map(str::to_string).collect()
    }

    /// Stable identity: the Workshop folder name (or the title for placeholders).
    pub fn key(&self) -> String {
        self.dir
            .as_ref()
            .and_then(|dir| dir.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.title.clone())
    }
}

/// Facts that cost a disk walk to find, so they are read when a wallpaper is selected.
#[derive(Clone, Default)]
pub struct WallpaperMeta {
    pub size_bytes: u64,
    pub resolution: Option<(u32, u32)>,
    /// Unix time the folder appeared (falls back to its last change).
    pub added: u64,
    /// Unix time of the last change of project.json.
    pub modified: u64,
}
