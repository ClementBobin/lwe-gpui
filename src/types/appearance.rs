//! How the window is laid out and how much the interface moves.

use serde::{Deserialize, Serialize};

use super::custom_theme::Sizes;

/// Where the navigation sits and how the details panel opens.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutMode {
    /// Labelled sidebar, details docked on the right.
    #[default]
    Sidebar,
    /// Narrow icon rail, details in a drawer over the grid.
    Rail,
    /// Tabs on top, floating playback dock, details docked on the right.
    Tabs,
}

impl LayoutMode {
    pub const ALL: [LayoutMode; 3] = [LayoutMode::Sidebar, LayoutMode::Rail, LayoutMode::Tabs];

    pub fn label(self) -> &'static str {
        match self {
            LayoutMode::Sidebar => "Sidebar",
            LayoutMode::Rail => "Icon rail",
            LayoutMode::Tabs => "Top tabs",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            LayoutMode::Sidebar => "Labelled sidebar, details always on the right.",
            LayoutMode::Rail => "Slim icon bar, details slide in when you pick a wallpaper.",
            LayoutMode::Tabs => "Tabs on top, floating playback dock, details on the right.",
        }
    }

    pub fn nav_width(self, sizes: &Sizes) -> f32 {
        match self {
            LayoutMode::Sidebar => sizes.sidebar_width,
            LayoutMode::Rail => sizes.rail_width,
            LayoutMode::Tabs => 0.,
        }
    }

    /// Whether the details panel takes its own column (else it floats over the page).
    pub fn docks_details(self) -> bool {
        self != LayoutMode::Rail
    }
}

/// The "Animations" setting.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    /// Full, or Reduced when the desktop asks for less motion.
    #[default]
    System,
    Full,
    Reduced,
    Off,
}

/// What is actually played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MotionLevel {
    Full,
    /// Short fades only: nothing moves or loops.
    Reduced,
    Off,
}

impl MotionMode {
    pub const ALL: [MotionMode; 4] = [MotionMode::System, MotionMode::Full, MotionMode::Reduced, MotionMode::Off];

    pub fn label(self) -> &'static str {
        match self {
            MotionMode::System => "System",
            MotionMode::Full => "Full",
            MotionMode::Reduced => "Reduced",
            MotionMode::Off => "Off",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            MotionMode::System => "Full, or Reduced when the desktop has animations turned off (read at start).",
            MotionMode::Full => "Slides, staggered cards, hover lift and a live equalizer.",
            MotionMode::Reduced => "Short fades only. Nothing slides or loops.",
            MotionMode::Off => "Changes are instant.",
        }
    }

    pub fn level(self, system_reduced: bool) -> MotionLevel {
        match self {
            MotionMode::System if system_reduced => MotionLevel::Reduced,
            MotionMode::System | MotionMode::Full => MotionLevel::Full,
            MotionMode::Reduced => MotionLevel::Reduced,
            MotionMode::Off => MotionLevel::Off,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_system_follows_the_desktop() {
        assert_eq!(MotionMode::System.level(true), MotionLevel::Reduced);
        assert_eq!(MotionMode::System.level(false), MotionLevel::Full);
        assert_eq!(MotionMode::Full.level(true), MotionLevel::Full);
        assert_eq!(MotionMode::Off.level(false), MotionLevel::Off);
    }
}
