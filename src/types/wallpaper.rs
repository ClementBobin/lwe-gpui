use std::path::PathBuf;

#[derive(Clone)]
pub struct Wallpaper {
    pub title: String,
    /// Lowercase project type: "scene", "video", "web"...
    pub kind: String,
    pub tags: String,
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
