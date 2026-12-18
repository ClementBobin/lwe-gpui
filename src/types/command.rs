/// Something the user asked for outside the window (the tray menu).
#[derive(Clone, Copy)]
pub enum Command {
    ShowWindow,
    Quit,
    PlayPlaylist(usize),
    Stop,
    Next,
    Previous,
}
