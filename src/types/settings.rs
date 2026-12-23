use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::types::{DisplayGroup, startup::StartupMode};
use crate::{config, types::WallpaperOverride};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scaling {
    Default,
    Fill,
    Fit,
    Stretch,
}

impl Scaling {
    pub const ALL: [Scaling; 4] = [Scaling::Fill, Scaling::Fit, Scaling::Stretch, Scaling::Default];

    pub fn label(self) -> &'static str {
        match self {
            Scaling::Default => "Default",
            Scaling::Fill => "Fill",
            Scaling::Fit => "Fit",
            Scaling::Stretch => "Stretch",
        }
    }

    /// Value of linux-wallpaperengine's `--scaling` option.
    fn flag(self) -> &'static str {
        match self {
            Scaling::Default => "default",
            Scaling::Fill => "fill",
            Scaling::Fit => "fit",
            Scaling::Stretch => "stretch",
        }
    }
}

/// Light or dark colors; System follows the desktop.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }
}

/// How big the wallpaper cards of the Installed grid are.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GridSize {
    Small,
    Medium,
    Large,
}

impl GridSize {
    pub const ALL: [GridSize; 3] = [GridSize::Small, GridSize::Medium, GridSize::Large];

    /// Smallest card width; the grid adds columns while that many fit.
    pub fn min_cell(self) -> f32 {
        match self {
            GridSize::Small => 140.,
            GridSize::Medium => 190.,
            GridSize::Large => 280.,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            GridSize::Small => "grid-3x3",
            GridSize::Medium => "grid-2x2",
            GridSize::Large => "square",
        }
    }
}

/// "1920x1080" as numbers.
pub fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.trim().to_lowercase().split_once('x').map(|(w, h)| (w.to_string(), h.to_string()))?;
    let (width, height) = (width.trim().parse::<u32>().ok()?, height.trim().parse::<u32>().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

/// Global preferences, saved as JSON in the user's config folder.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub pause_on_fullscreen: bool,
    pub mute_audio: bool,
    pub keep_playing_with_other_audio: bool,
    pub audio_reactive: bool,
    pub volume: u8,
    pub fps: u32,
    pub scaling: Scaling,
    pub disable_mouse: bool,
    pub disable_parallax: bool,
    pub disable_particles: bool,
    pub show_status_bar: bool,
    /// Desktop notification with the title when a playlist launches a wallpaper.
    pub notify_playlist: bool,
    /// The colored compatibility dot on wallpaper cards.
    pub show_compat_dot: bool,
    /// Play animated (GIF) previews; off shows their first frame.
    pub animate_previews: bool,
    /// Ids of the Discover sections shown first (the starred ones).
    pub workshop_favorites: Vec<String>,
    /// Keep the app alive in the system tray when the window is closed.
    pub run_in_background: bool,
    /// Show a tray icon at all. Read when the app starts.
    pub tray_enabled: bool,
    /// Start with the desktop session (an autostart entry is written for it).
    pub launch_on_startup: bool,
    /// When started with the session, stay in the tray instead of opening the window.
    pub minimize_on_startup: bool,
    /// What to play when the app starts (see `StartupMode`).
    pub startup_mode: StartupMode,
    /// The wallpaper or playlist for `StartupMode::Chosen` (see `startup::Pick`).
    pub startup_choice: String,
    pub theme: ThemeMode,
    pub grid_size: GridSize,
    /// Scaling chosen for one monitor (by name); monitors not listed use `scaling`.
    pub monitor_scaling: HashMap<String, Scaling>,
    /// Monitors that one wallpaper can be stretched across (`--screen-span`).
    pub display_groups: Vec<DisplayGroup>,
    /// Set RGB hardware to the wallpaper's main color through OpenRGB's SDK server.
    pub led_enabled: bool,
    /// Where that server listens (OpenRGB's default is 127.0.0.1:6742).
    pub led_host: String,
    pub led_port: u16,
    /// LEDs follow the screen edges in real time instead of one wallpaper color.
    pub led_ambilight: bool,
    /// The monitor Ambilight follows. Empty: the primary one.
    pub led_monitor: String,
    /// LEDs from the bottom left corner to the strip's first one.
    pub led_offset: u16,
    /// The strip goes counterclockwise.
    pub led_reverse: bool,
    /// Where each RGB device (by name) sits around the screen.
    pub led_places: std::collections::BTreeMap<String, crate::types::led::Place>,
    pub led_pattern: crate::types::led::KeyPattern,
    pub led_mode: crate::types::led::Mode,
    /// Color of the single mode and of the key brush, "#rrggbb".
    pub led_color: String,
    /// Per-key colors, such as {"W": "#ff0000"}.
    pub led_keys: std::collections::BTreeMap<String, String>,
    /// How many wallpapers the compatibility scan tests at once (1 to 8).
    pub scan_workers: usize,
    /// A scan skips wallpapers that already have a result, unless they changed since.
    pub scan_only_new: bool,
    /// Folder of Wallpaper Engine's `assets`, for when the renderer does not find it by itself
    /// (`--assets-dir`). Empty means automatic.
    pub assets_dir: String,
    /// The tinted gradient behind the app; off gives a flat background.
    pub background_gradient: bool,
    /// Run the renderer in a normal window (`--window`) instead of on the desktop background.
    pub window_mode: bool,
    /// Size of that window as "1920x1080"; empty means 1920x1080.
    pub window_size: String,
    /// Steam account for `steamcmd` downloads (it must have logged in once already).
    pub steam_user: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            mute_audio: false,
            keep_playing_with_other_audio: false,
            audio_reactive: true,
            volume: 100,
            fps: 60,
            scaling: Scaling::Fill,
            disable_mouse: false,
            disable_parallax: false,
            disable_particles: false,
            show_status_bar: true,
            notify_playlist: true,
            show_compat_dot: true,
            animate_previews: true,
            workshop_favorites: crate::types::DEFAULT_FAVORITES.iter().map(|id| id.to_string()).collect(),
            run_in_background: true,
            tray_enabled: true,
            launch_on_startup: false,
            minimize_on_startup: false,
            startup_mode: StartupMode::Nothing,
            startup_choice: String::new(),
            theme: ThemeMode::System,
            grid_size: GridSize::Medium,
            monitor_scaling: HashMap::new(),
            display_groups: Vec::new(),
            led_enabled: false,
            led_host: "127.0.0.1".to_string(),
            led_port: 6742,
            led_ambilight: false,
            led_monitor: String::new(),
            led_offset: 0,
            led_reverse: false,
            led_places: Default::default(),
            led_pattern: Default::default(),
            led_keys: Default::default(),
            led_mode: Default::default(),
            led_color: "#ff0000".to_string(),
            scan_workers: 3,
            scan_only_new: true,
            assets_dir: String::new(),
            background_gradient: true,
            window_mode: false,
            window_size: String::new(),
            steam_user: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        config::load("settings.json")
    }

    pub fn save(&self) {
        config::save("settings.json", self);
    }

    /// The assets folder to hand to the renderer: the typed path without spaces around it, or
    /// nothing when it is empty. A leading `~/` means the home folder.
    pub fn assets_arg(&self) -> Option<String> {
        let path = self.assets_dir.trim();
        if path.is_empty() {
            return None;
        }
        match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => Some(std::path::Path::new(&home).join(rest).to_string_lossy().into_owned()),
            _ => Some(path.to_string()),
        }
    }

    /// The assets folder to take from something dropped on the setting (from a file manager).
    /// A folder named like `assets` is taken as it is; a folder that holds one (the Wallpaper
    /// Engine folder of Steam, or `steamapps/common/wallpaper_engine`) gives that `assets`
    /// folder; a file gives the folder it is in, looked at the same way.
    pub fn assets_from_drop(paths: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
        let first = paths.first()?;
        let folder = if first.is_dir() { first.clone() } else { first.parent()?.to_path_buf() };
        let inside = folder.join("assets");
        if inside.is_dir() { Some(inside) } else { folder.is_dir().then_some(folder) }
    }

    /// Command line options for linux-wallpaperengine. Check them with `--help`.
    ///
    /// `audio` holds the per-wallpaper overrides (audio, scaling, mouse, parallax); `screen` is the monitor it runs on. `silent` forces silence
    /// whatever the settings say (used when the same wallpaper already plays sound on another monitor).
    pub fn renderer_args(&self, audio: &WallpaperOverride, silent: bool, screen: &str) -> Vec<String> {
        let volume = audio.volume.unwrap_or(self.volume);
        let muted = silent || audio.muted.unwrap_or(self.mute_audio);
        let reactive = audio.reactive.unwrap_or(self.audio_reactive);
        let mut args = vec![
            "--fps".to_string(),
            self.fps.to_string(),
            "--scaling".to_string(),
            // A wallpaper's own scaling wins over the monitor's, which wins over the global one.
            audio
                .scaling
                .or_else(|| self.monitor_scaling.get(screen).copied())
                .unwrap_or(self.scaling)
                .flag()
                .to_string(),
            "--volume".to_string(),
            volume.to_string(),
        ];
        let flags = [
            (muted, "--silent"),
            (self.keep_playing_with_other_audio, "--noautomute"),
            (!reactive, "--no-audio-processing"),
            (!self.pause_on_fullscreen, "--no-fullscreen-pause"),
            (audio.disable_mouse.unwrap_or(self.disable_mouse), "--disable-mouse"),
            (audio.disable_parallax.unwrap_or(self.disable_parallax), "--disable-parallax"),
            (self.disable_particles, "--disable-particles"),
        ];
        args.extend(flags.iter().filter(|(on, _)| *on).map(|(_, flag)| flag.to_string()));
        for (name, value) in &audio.properties {
            args.extend(["--set-property".to_string(), format!("{name}={value}")]);
        }
        if let Some(dir) = self.assets_arg() {
            args.extend(["--assets-dir".to_string(), dir]);
        }
        if self.window_mode {
            // Geometry is XxYxWxH. The backend then skips `--screen-root`.
            let (width, height) = parse_size(&self.window_size).unwrap_or((1920, 1080));
            args.extend(["--window".to_string(), format!("0x0x{width}x{height}")]);
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_properties_become_set_property_options() {
        let mut wallpaper = WallpaperOverride::default();
        wallpaper.properties.insert("bloom".into(), "1".into());
        wallpaper.properties.insert("speed".into(), "0.5".into());
        let args = Settings::default().renderer_args(&wallpaper, false, "DP-1");
        let found: Vec<&str> = args.windows(2).filter(|pair| pair[0] == "--set-property").map(|pair| pair[1].as_str()).collect();
        assert_eq!(found, ["bloom=1", "speed=0.5"]);
        assert!(!Settings::default().renderer_args(&WallpaperOverride::default(), false, "DP-1").contains(&"--set-property".to_string()));
    }

    #[test]
    fn a_dropped_folder_gives_the_assets_folder() {
        let root = std::env::temp_dir().join(format!("lwe-drop-{}", std::process::id()));
        let engine = root.join("wallpaper_engine");
        std::fs::create_dir_all(engine.join("assets")).unwrap();
        std::fs::write(engine.join("file.txt"), "x").unwrap();
        // The Wallpaper Engine folder holds `assets`: that one is used.
        assert_eq!(Settings::assets_from_drop(&[engine.clone()]), Some(engine.join("assets")));
        // `assets` itself has no assets inside: used as it is.
        assert_eq!(Settings::assets_from_drop(&[engine.join("assets")]), Some(engine.join("assets")));
        // A file stands for the folder it is in.
        assert_eq!(Settings::assets_from_drop(&[engine.join("file.txt")]), Some(engine.join("assets")));
        assert_eq!(Settings::assets_from_drop(&[]), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn assets_folder_is_passed_only_when_set() {
        let none = Settings::default().renderer_args(&WallpaperOverride::default(), false, "DP-1");
        assert!(!none.contains(&"--assets-dir".to_string()));
        let settings = Settings { assets_dir: "  /games/we/assets ".into(), ..Settings::default() };
        let args = settings.renderer_args(&WallpaperOverride::default(), false, "DP-1");
        let at = args.iter().position(|arg| arg == "--assets-dir").expect("option present");
        assert_eq!(args[at + 1], "/games/we/assets");
    }
}
