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
    /// When the timer ends during a video, wait until that video's loop ends.
    #[serde(default = "yes")]
    pub wait_for_video: bool,
}

fn yes() -> bool {
    true
}

/// A video starts a moment after the wallpaper is applied (the renderer has to start first),
/// so its loops end this long after multiples of its length.
const START_LAG: f64 = 1.5;

/// Whether a playlist should move on. `elapsed` is the time since the wallpaper was applied.
/// With the length of the video that is playing, the timer waits for the end of the loop in
/// progress: the first multiple of the length that is not before the timer.
pub fn switch_due(elapsed: f64, interval_secs: u32, video_secs: Option<f64>) -> bool {
    let interval = f64::from(interval_secs);
    match video_secs.filter(|&length| length > 0.5) {
        Some(length) => elapsed >= (interval / length).ceil() * length + START_LAG,
        None => elapsed >= interval,
    }
}

impl Playlist {
    pub const INTERVALS: [(&'static str, u32); 6] =
        [("15 s", 15), ("1 min", 60), ("5 min", 300), ("10 min", 600), ("30 min", 1800), ("1 h", 3600)];

    pub fn new(name: String) -> Self {
        Self { name, keys: Vec::new(), interval_secs: 300, random: false, wait_for_video: true }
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
    /// Where it was started, so each step goes there too.
    pub screens: crate::app::Screens,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_finishes_its_loop_before_the_playlist_moves_on() {
        // 60 s timer, 25 s video: loops end at 25, 50, 75. The timer is up at 60: wait for 75.
        assert!(!switch_due(60., 60, Some(25.)));
        assert!(!switch_due(75., 60, Some(25.)), "the lag of the renderer start is counted");
        assert!(switch_due(76.5, 60, Some(25.)));
        // Longer than the timer: the first loop has to end.
        assert!(!switch_due(60., 60, Some(100.)));
        assert!(switch_due(101.5, 60, Some(100.)));
        // Not a video (or no length known): the timer alone decides.
        assert!(switch_due(60., 60, None));
        assert!(!switch_due(59., 60, None));
        // A video that is an exact multiple of the timer.
        assert!(switch_due(60. + START_LAG, 60, Some(30.)));
    }

    #[test]
    fn old_playlists_without_the_option_wait_for_videos() {
        let playlist: Playlist = serde_json::from_str(r#"{"name":"a","keys":[],"interval_secs":60,"random":false}"#).unwrap();
        assert!(playlist.wait_for_video);
    }
}

