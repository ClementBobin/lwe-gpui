use std::time::Instant;

use serde::{Deserialize, Serialize};

/// A rotation of wallpapers, saved in `playlists.json`.
#[derive(Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    /// Wallpaper keys (see `Wallpaper::key`), so the list survives library changes.
    pub keys: Vec<String>,
    pub interval_secs: u32,
    pub random: bool,
}

impl Playlist {
    pub const INTERVALS: [(&'static str, u32); 6] =
        [("15 s", 15), ("1 min", 60), ("5 min", 300), ("10 min", 600), ("30 min", 1800), ("1 h", 3600)];

    pub fn new(name: String) -> Self {
        Self { name, keys: Vec::new(), interval_secs: 300, random: false }
    }

    pub fn interval_label(&self) -> &'static str {
        Self::INTERVALS
            .iter()
            .find(|(_, secs)| *secs == self.interval_secs)
            .map_or("custom", |(label, _)| label)
    }
}

/// A playlist being created or edited, not saved yet.
pub struct PlaylistDraft {
    /// Position in the saved list, or `None` for a new playlist.
    pub index: Option<usize>,
    pub playlist: Playlist,
    pub error: Option<&'static str>,
}

/// The playlist that is currently rotating.
#[derive(Clone, Copy)]
pub struct Running {
    pub playlist: usize,
    /// When the current wallpaper was applied.
    pub since: Instant,
    /// Started on every monitor, so each step goes to every monitor too.
    pub all: bool,
}
