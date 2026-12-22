//! Size and resolution of a wallpaper folder, read when the wallpaper is selected.

use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::types::WallpaperMeta;

/// Total size of every file below `dir`.
fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .filter_map(Result::ok)
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => folder_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Resolution of the first video (through `ffprobe`) or else the first image that is not a
/// preview, like the reference app. Scenes usually have neither: they report no resolution.
fn resolution(dir: &Path) -> Option<(u32, u32)> {
    let files: Vec<_> = fs::read_dir(dir).ok()?.filter_map(Result::ok).map(|entry| entry.path()).collect();
    let extension = |path: &Path| path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

    if let Some(video) = files.iter().find(|p| ["mp4", "webm", "avi", "mkv"].contains(&extension(p).as_str())) {
        let output = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0"])
            .arg(video)
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let (width, height) = text.trim().split_once(',')?;
        return Some((width.trim().parse().ok()?, height.trim().parse().ok()?)).filter(|&(w, h)| w > 0 && h > 0);
    }

    let image = files.iter().find(|p| {
        ["png", "jpg", "jpeg", "bmp"].contains(&extension(p).as_str())
            && !p.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("preview"))
    })?;
    imagesize::size(image).ok().map(|size| (size.width as u32, size.height as u32))
}

/// Length in seconds of the video of a video wallpaper (through `ffprobe`): the file named in
/// `project.json`, else the first video in the folder. `None` when there is no video or no
/// `ffprobe`.
pub fn video_seconds(dir: &Path) -> Option<f64> {
    let named = fs::read_to_string(dir.join("project.json"))
        .ok()
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|project| project["file"].as_str().map(|file| dir.join(file)));
    let video = named.filter(|path| path.is_file()).or_else(|| {
        fs::read_dir(dir).ok()?.filter_map(Result::ok).map(|entry| entry.path()).find(|path| {
            path.extension().is_some_and(|e| ["mp4", "webm", "avi", "mkv"].contains(&e.to_string_lossy().to_lowercase().as_str()))
        })
    })?;
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(video)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout).trim().parse().ok().filter(|&seconds: &f64| seconds > 0.)
}

/// Unix time a wallpaper folder last changed: its newest of the folder itself and project.json.
pub fn modified(dir: &Path) -> u64 {
    let of = |path: &Path| unix(fs::metadata(path).and_then(|meta| meta.modified())).unwrap_or(0);
    of(dir).max(of(&dir.join("project.json")))
}

fn unix(time: std::io::Result<SystemTime>) -> Option<u64> {
    time.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

pub fn read(dir: &Path) -> WallpaperMeta {
    let folder = fs::metadata(dir).ok();
    let project = fs::metadata(dir.join("project.json")).ok();
    let modified = project
        .as_ref()
        .and_then(|m| unix(m.modified()))
        .or_else(|| folder.as_ref().and_then(|m| unix(m.modified())))
        .unwrap_or(0);
    // Not every filesystem records when a file was created.
    let added = folder.as_ref().and_then(|m| unix(m.created())).unwrap_or(modified);
    WallpaperMeta { size_bytes: folder_size(dir), resolution: resolution(dir), added, modified }
}

/// "16.5 MB", "820 KB"...
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(16 * 1024 * 1024 + 512 * 1024), "16.5 MB");
    }
}
