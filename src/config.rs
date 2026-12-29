//! JSON files in the user's config folder (`~/.config/lwe-gpui/`).

use std::{fs, path::PathBuf};

use serde::{Serialize, de::DeserializeOwned};

/// `$XDG_*` folder if set, else `~/<fallback>`; always followed by `lwe-gpui`.
fn app_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
        .unwrap_or_default()
        .join("lwe-gpui")
}

pub fn path(file: &str) -> PathBuf {
    app_dir("XDG_CONFIG_HOME", ".config").join(file)
}

/// Downloaded files that can be thrown away (Workshop previews).
pub fn cache_dir() -> PathBuf {
    app_dir("XDG_CACHE_HOME", ".cache")
}

/// Files the app keeps (wallpapers downloaded with steamcmd).
pub fn data_dir() -> PathBuf {
    app_dir("XDG_DATA_HOME", ".local/share")
}

/// Reads a file, or returns the default when it is missing or unreadable.
pub fn load<T: DeserializeOwned + Default>(file: &str) -> T {
    fs::read_to_string(path(file))
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Writes a file. Errors are ignored: losing a preference must not crash the app.
pub fn save<T: Serialize>(file: &str, value: &T) {
    let path = path(file);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(value) {
        let _ = fs::write(path, json);
    }
}
