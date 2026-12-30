//! The application menu entry, for builds that no package installed: the app writes
//! `assets/lwe-gpui.desktop` and its icon into `~/.local/share` when it starts.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

const ENTRY: &str = include_str!("../../assets/lwe-gpui.desktop");
const ICON: &str = include_str!("../../assets/lwe-gpui.svg");
const ENTRY_PATH: &str = "applications/lwe-gpui.desktop";
const ICON_PATH: &str = "icons/hicolor/scalable/apps/lwe-gpui.svg";
/// Marks the entry as written by the app, so one you wrote yourself is never touched.
const MARKER: &str = "X-LWE-GPUI-Generated=true";

pub fn install() -> io::Result<()> {
    let exe = match std::env::var_os("LWE_GPUI_LAUNCHER") {
        Some(launcher) => PathBuf::from(launcher),
        None => std::env::current_exe()?,
    };
    // Nix brings its own entry, and a `nix run` build disappears at the next garbage collection.
    if exe.starts_with("/nix/store") {
        return Ok(());
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let shared = std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    let packaged = std::env::split_paths(&shared).any(|dir| dir != data && dir.join(ENTRY_PATH).exists());
    write_entry(&data, &exe, packaged)
}

fn write_entry(data: &Path, exe: &Path, packaged: bool) -> io::Result<()> {
    let entry = data.join(ENTRY_PATH);
    let ours = match fs::read_to_string(&entry) {
        Ok(text) if !text.contains(MARKER) => return Ok(()),
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    // A package installed one since: ours would hide it.
    if packaged {
        return if ours.is_some() { fs::remove_file(entry) } else { Ok(()) };
    }
    let text = entry_for(exe);
    if ours.as_ref() != Some(&text) {
        write(&entry, &text)?;
    }
    let icon = data.join(ICON_PATH);
    if fs::read_to_string(&icon).ok().as_deref() != Some(ICON) {
        write(&icon, ICON)?;
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text)
}

/// The shipped entry, starting the program at `exe`. The path is quoted and escaped as the
/// desktop entry specification asks, so spaces and the like survive.
fn entry_for(exe: &Path) -> String {
    let mut quoted = String::new();
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    let entry = ENTRY.replace("Exec=lwe-gpui\n", &format!("Exec=\"{quoted}\"\n"));
    format!("{entry}{MARKER}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_entry_and_gives_way_to_a_packaged_one() {
        let data = std::env::temp_dir().join(format!("lwe-gpui-entry-{}", std::process::id()));
        let (entry, exe) = (data.join(ENTRY_PATH), Path::new("/opt/my apps/lwe-gpui"));

        write_entry(&data, exe, false).unwrap();
        assert!(fs::read_to_string(&entry).unwrap().contains("Exec=\"/opt/my apps/lwe-gpui\"\n"));
        assert!(data.join(ICON_PATH).exists());
        write_entry(&data, exe, true).unwrap();
        assert!(!entry.exists());

        // One you wrote yourself stays as it is.
        fs::write(&entry, "[Desktop Entry]\n").unwrap();
        write_entry(&data, exe, false).unwrap();
        assert_eq!(fs::read_to_string(&entry).unwrap(), "[Desktop Entry]\n");
        fs::remove_dir_all(data).unwrap();
    }
}
