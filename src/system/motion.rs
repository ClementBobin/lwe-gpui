//! Whether the desktop asks for less motion. GPUI does not read this by itself.

use std::process::Command;

/// GNOME and GTK keep it in `enable-animations`, KDE as an animation speed of 0.
pub fn prefers_reduced() -> bool {
    let gtk = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .is_ok_and(|out| out.stdout.starts_with(b"false"));
    gtk || kde_animations_off()
}

fn kde_animations_off() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config")));
    let Some(config) = config else { return false };
    std::fs::read_to_string(config.join("kdeglobals"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "AnimationDurationFactor=0"))
}
