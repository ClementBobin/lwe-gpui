//! "Launch on startup": a systemd user unit in `~/.config/systemd/user/`.

use std::{
    fs, io,
    path::PathBuf,
    process::Command,
};

const UNIT_NAME: &str = "lwe-gpui.service";

fn unit_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_default()
        .join("systemd")
        .join("user")
        .join(UNIT_NAME)
}

fn systemctl_user(args: &[&str]) -> io::Result<()> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "systemctl --user {} failed with status {status}",
            args.join(" ")
        )))
    }
}

/// Writes or removes the systemd user unit and syncs its enabled state.
/// With `hidden`, the app starts in the tray without opening its window.
pub fn sync(enabled: bool, hidden: bool) -> io::Result<()> {
    let path = unit_path();

    if !enabled {
        let _ = Command::new("systemctl")
            .args(["--user", "disable", UNIT_NAME])
            .status();

        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }

        let _ = systemctl_user(&["daemon-reload"]);
        return Ok(());
    }

    // A packaged build starts through a wrapper script that sets PATH; start that, not the
    // binary behind it.
    let exe = match std::env::var_os("LWE_GPUI_LAUNCHER") {
        Some(launcher) => PathBuf::from(launcher),
        None => std::env::current_exe()?,
    };
    let exec_arg = if hidden { " --background" } else { "" };

    // Systemd ExecStart uses space-separated tokens; quote if the path contains spaces.
    let exec_start = format!("\"{}\"{exec_arg}", exe.display());

    let unit = format!(
        "[Unit]\n\
         Description=Linux Wallpaper Engine\n\
         After=graphical-session.target\n\
         PartOf=graphical-session.target\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={exec_start}\n\
         Restart=on-failure\n\
         \n\
         [Install]\n\
         WantedBy=graphical-session.target\n"
    );

    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(&path, unit)?;

    // Reload and enable symlink creation; ignore failure if running outside a live user bus.
    if let Err(err) = systemctl_user(&["daemon-reload"]) {
        eprintln!("warning: {err}");
    }
    if let Err(err) = systemctl_user(&["enable", UNIT_NAME]) {
        eprintln!("warning: {err}");
    }

    Ok(())
}