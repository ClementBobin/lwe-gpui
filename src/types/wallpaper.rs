use std::path::PathBuf;

#[derive(Clone)]
pub struct Wallpaper {
    pub title: String,
    /// Lowercase project type: "scene", "video", "web"...
    pub kind: String,
    pub tags: String,
    /// From project.json; "Workshop" for Workshop items without one.
    pub author: String,
    /// Folder handed to linux-wallpaperengine; `None` for placeholders.
    pub dir: Option<PathBuf>,
    pub preview: Option<PathBuf>,
}

impl Wallpaper {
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
}
