use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::{
    transitions::{DEFAULT_MS, Transition},
    types::{Filters, LibrarySort, Scaling, Settings},
};

/// Settings that replace the global ones while a playlist is rotating. `None` means "use the
/// global setting". A wallpaper's own override still wins over these.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistOverrides {
    pub scaling: Option<Scaling>,
    pub volume: Option<u8>,
    /// Audio reactive effects.
    pub reactive: Option<bool>,
    pub disable_mouse: Option<bool>,
    pub disable_parallax: Option<bool>,
    pub disable_particles: Option<bool>,
}

impl PlaylistOverrides {
    /// How many settings are overridden.
    pub fn count(&self) -> usize {
        [
            self.scaling.is_some(),
            self.volume.is_some(),
            self.reactive.is_some(),
            self.disable_mouse.is_some(),
            self.disable_parallax.is_some(),
            self.disable_particles.is_some(),
        ]
        .into_iter()
        .filter(|&set| set)
        .count()
    }

    /// The global settings with these on top.
    pub fn apply(&self, settings: &Settings) -> Settings {
        let mut result = settings.clone();
        if let Some(scaling) = self.scaling {
            result.scaling = scaling;
            // The playlist's choice also beats the per-monitor one.
            result.monitor_scaling.clear();
        }
        result.volume = self.volume.unwrap_or(result.volume);
        result.audio_reactive = self.reactive.unwrap_or(result.audio_reactive);
        result.disable_mouse = self.disable_mouse.unwrap_or(result.disable_mouse);
        result.disable_parallax = self.disable_parallax.unwrap_or(result.disable_parallax);
        result.disable_particles = self.disable_particles.unwrap_or(result.disable_particles);
        result
    }
}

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
    /// Keep rotating while the wallpaper is paused from the tray.
    #[serde(default)]
    pub change_while_paused: bool,
    /// Start on the first wallpaper of the list, also with random order.
    #[serde(default)]
    pub start_with_first: bool,
    /// With `start_with_first`: the first wallpaper is only an opening, not part of the rotation.
    #[serde(default)]
    pub first_only_at_start: bool,
    #[serde(default)]
    pub transition: Transition,
    #[serde(default = "default_ms")]
    pub transition_ms: u32,
    #[serde(default)]
    pub overrides: PlaylistOverrides,
}

fn default_ms() -> u32 {
    DEFAULT_MS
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

/// The units of the rotation interval field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IntervalUnit {
    Seconds,
    Minutes,
    Hours,
}

impl IntervalUnit {
    pub const ALL: [IntervalUnit; 3] = [IntervalUnit::Seconds, IntervalUnit::Minutes, IntervalUnit::Hours];

    pub fn label(self) -> &'static str {
        match self {
            IntervalUnit::Seconds => "s",
            IntervalUnit::Minutes => "min",
            IntervalUnit::Hours => "h",
        }
    }

    pub fn seconds(self) -> u32 {
        match self {
            IntervalUnit::Seconds => 1,
            IntervalUnit::Minutes => 60,
            IntervalUnit::Hours => 3600,
        }
    }

    /// The largest unit that shows `secs` as a whole number, and that number.
    pub fn split(secs: u32) -> (u32, IntervalUnit) {
        let unit = [IntervalUnit::Hours, IntervalUnit::Minutes]
            .into_iter()
            .find(|unit| secs >= unit.seconds() && secs.is_multiple_of(unit.seconds()))
            .unwrap_or(IntervalUnit::Seconds);
        (secs / unit.seconds(), unit)
    }
}

/// The shortest interval: a renderer needs a few seconds to start.
const MIN_INTERVAL: u32 = 5;

/// The seconds typed in the interval field, or `None` when it is not a usable interval.
pub fn parse_interval(text: &str, unit: IntervalUnit) -> Option<u32> {
    text.parse::<u32>().ok()?.checked_mul(unit.seconds()).filter(|&secs| secs >= MIN_INTERVAL)
}

impl Playlist {
    pub fn new(name: String) -> Self {
        Self {
            name,
            keys: Vec::new(),
            interval_secs: 300,
            random: false,
            wait_for_video: true,
            change_while_paused: false,
            start_with_first: false,
            first_only_at_start: false,
            transition: Transition::default(),
            transition_ms: DEFAULT_MS,
            overrides: PlaylistOverrides::default(),
        }
    }

    pub fn interval_label(&self) -> String {
        let (number, unit) = IntervalUnit::split(self.interval_secs);
        format!("{number} {}", unit.label())
    }

    /// The wallpapers that take turns, out of the installed ones in list order. With "first
    /// only at start", the first wallpaper of the list is left out once others exist.
    pub fn rotation(&self, items: &[usize]) -> Vec<usize> {
        let skip = usize::from(self.start_with_first && self.first_only_at_start && items.len() > 1);
        items[skip..].to_vec()
    }
}

/// A playlist being created or edited, not saved yet, with the state of the editor.
pub struct PlaylistDraft {
    /// Position in the saved list, or `None` for a new playlist.
    pub index: Option<usize>,
    pub playlist: Playlist,
    pub error: Option<&'static str>,
    /// The interval field as typed, and its unit.
    pub interval_text: String,
    pub unit: IntervalUnit,
    /// Search, filters and order of the wallpaper picker.
    pub query: String,
    pub filters: Filters,
    pub sort: LibrarySort,
    pub sort_desc: bool,
    /// The Scaling list inside the Overrides menu is open.
    pub scaling_open: bool,
}

impl PlaylistDraft {
    pub fn new(index: Option<usize>, playlist: Playlist) -> Self {
        let (number, unit) = IntervalUnit::split(playlist.interval_secs);
        Self {
            index,
            playlist,
            error: None,
            interval_text: number.to_string(),
            unit,
            query: String::new(),
            filters: Filters::default(),
            sort: LibrarySort::Name,
            sort_desc: false,
            scaling_open: false,
        }
    }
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
        assert!(!playlist.change_while_paused && !playlist.start_with_first);
        assert_eq!(playlist.transition, Transition::None);
        assert_eq!(playlist.overrides.count(), 0);
    }

    #[test]
    fn intervals_read_in_the_largest_whole_unit() {
        assert_eq!(IntervalUnit::split(15), (15, IntervalUnit::Seconds));
        assert_eq!(IntervalUnit::split(90), (90, IntervalUnit::Seconds));
        assert_eq!(IntervalUnit::split(300), (5, IntervalUnit::Minutes));
        assert_eq!(IntervalUnit::split(7200), (2, IntervalUnit::Hours));
        assert_eq!(parse_interval("15", IntervalUnit::Minutes), Some(900));
        assert_eq!(parse_interval("2", IntervalUnit::Seconds), None, "too short");
        assert_eq!(parse_interval("", IntervalUnit::Minutes), None);
        assert_eq!(parse_interval("4000000000", IntervalUnit::Hours), None, "overflow");
    }

    #[test]
    fn the_opening_wallpaper_can_stay_out_of_the_rotation() {
        let mut playlist = Playlist::new("a".into());
        playlist.first_only_at_start = true;
        assert_eq!(playlist.rotation(&[4, 5, 6]), [4, 5, 6], "needs start with first");
        playlist.start_with_first = true;
        assert_eq!(playlist.rotation(&[4, 5, 6]), [5, 6]);
        assert_eq!(playlist.rotation(&[4]), [4]);
    }

    #[test]
    fn overrides_replace_only_what_they_set() {
        let mut settings = Settings::default();
        settings.monitor_scaling.insert("DP-1".into(), Scaling::Fit);
        let none = PlaylistOverrides::default().apply(&settings);
        assert_eq!(none.volume, 100);
        assert!(none.monitor_scaling.contains_key("DP-1"));
        let overrides = PlaylistOverrides { volume: Some(30), scaling: Some(Scaling::Stretch), disable_particles: Some(true), ..Default::default() };
        let args = overrides.apply(&settings).renderer_args(&Default::default(), false, "DP-1");
        let value = |flag: &str| args[args.iter().position(|arg| arg == flag).unwrap() + 1].clone();
        assert_eq!(value("--volume"), "30");
        assert_eq!(value("--scaling"), "stretch");
        assert!(args.contains(&"--disable-particles".to_string()));
    }
}

