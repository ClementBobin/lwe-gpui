//! "Launch on startup": an XDG autostart entry in `~/.config/autostart/`.

use std::{fs, io, path::PathBuf};

fn entry_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_default()
        .join("autostart")
        .join("lwe-gpui.desktop")
}

/// Writes the entry (`enabled`) or removes it. With `hidden` the app starts in the tray
/// without opening its window.
pub fn sync(enabled: bool, hidden: bool) -> io::Result<()> {
    let path = entry_path();
    if !enabled {
        return match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe()?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Linux Wallpaper Engine\nIcon=preferences-desktop-wallpaper\n\
         Exec=\"{}\"{}\nX-GNOME-Autostart-enabled=true\n",
        exe.display(),
        if hidden { " --background" } else { "" },
    );
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, entry)
}
