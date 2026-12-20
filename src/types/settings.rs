use serde::{Deserialize, Serialize};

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
    /// The colored compatibility dot on wallpaper cards.
    pub show_compat_dot: bool,
    /// Keep the app alive in the system tray when the window is closed.
    pub run_in_background: bool,
    /// Steam Web API key for browsing the Workshop. `STEAM_API_KEY` also works.
    pub steam_api_key: String,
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
            show_compat_dot: true,
            run_in_background: true,
            steam_api_key: String::new(),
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

    /// Command line options for linux-wallpaperengine. Check them with `--help`.
    ///
    /// `audio` holds the per-wallpaper overrides (audio, scaling, mouse, parallax). `silent` forces silence
    /// whatever the settings say (used when the same wallpaper already plays sound on another monitor).
    pub fn renderer_args(&self, audio: &WallpaperOverride, silent: bool) -> Vec<String> {
        let volume = audio.volume.unwrap_or(self.volume);
        let muted = silent || audio.muted.unwrap_or(self.mute_audio);
        let reactive = audio.reactive.unwrap_or(self.audio_reactive);
        let mut args = vec![
            "--fps".to_string(),
            self.fps.to_string(),
            "--scaling".to_string(),
            audio.scaling.unwrap_or(self.scaling).flag().to_string(),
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
        args
    }
}
