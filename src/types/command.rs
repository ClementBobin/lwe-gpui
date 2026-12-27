/// Something the user asked for outside the window (the tray menu).
#[derive(Clone)]
pub enum Command {
    ShowWindow,
    Quit,
    PlayPlaylist(usize),
    Stop,
    Next,
    Previous,
    ToggleMute,
    TogglePause,
    /// A random wallpaper on the target monitor.
    Random,
    /// A wallpaper from the recent list, by key.
    PlayRecent(String),
}
