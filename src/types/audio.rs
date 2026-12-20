use serde::{Deserialize, Serialize};

/// Audio settings of one wallpaper. `None` means "use the global setting".
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioOverride {
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    pub reactive: Option<bool>,
}

impl AudioOverride {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

use crate::types::Display;

/// What each monitor should play: `(monitor, wallpaper, silent)`.
///
/// `screens` says which wallpaper (library position) each monitor shows. When several monitors
/// show the same wallpaper, only the first one keeps its sound, and the primary monitor is
/// always first. The others are silent, so the audio is never doubled.
pub fn plan(displays: &[Display], screens: &[(String, usize)]) -> Vec<(String, usize, bool)> {
    let mut order: Vec<&Display> = displays.iter().collect();
    order.sort_by_key(|display| !display.primary);
    let mut heard: Vec<usize> = Vec::new();
    let mut plan = Vec::new();
    for display in order {
        if let Some(&(_, wallpaper)) = screens.iter().find(|(screen, _)| *screen == display.name) {
            plan.push((display.name.clone(), wallpaper, heard.contains(&wallpaper)));
            heard.push(wallpaper);
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(name: &str, primary: bool) -> Display {
        Display { name: name.into(), width: 1920, height: 1080, x: 0, y: 0, primary }
    }

    fn screens(list: &[(&str, usize)]) -> Vec<(String, usize)> {
        list.iter().map(|&(name, wallpaper)| (name.to_string(), wallpaper)).collect()
    }

    #[test]
    fn same_wallpaper_plays_sound_once_on_the_primary_monitor() {
        // DP-1 is listed first but HDMI-1 is the primary one.
        let displays = [display("DP-1", false), display("HDMI-1", true)];
        let plan = plan(&displays, &screens(&[("DP-1", 3), ("HDMI-1", 3)]));
        assert_eq!(plan, vec![("HDMI-1".into(), 3, false), ("DP-1".into(), 3, true)]);
    }

    #[test]
    fn different_wallpapers_each_keep_their_sound() {
        let displays = [display("DP-1", true), display("HDMI-1", false)];
        let plan = plan(&displays, &screens(&[("DP-1", 1), ("HDMI-1", 2)]));
        assert!(plan.iter().all(|(_, _, silent)| !silent));
    }

    #[test]
    fn sound_moves_to_the_remaining_monitor_when_the_owner_changes() {
        let displays = [display("DP-1", true), display("HDMI-1", false)];
        // The primary switches to another wallpaper: HDMI-1 is now the only one showing 5.
        let plan = plan(&displays, &screens(&[("DP-1", 9), ("HDMI-1", 5)]));
        assert_eq!(plan, vec![("DP-1".into(), 9, false), ("HDMI-1".into(), 5, false)]);
    }

    #[test]
    fn monitors_without_a_wallpaper_are_left_out() {
        let displays = [display("DP-1", true), display("HDMI-1", false)];
        assert_eq!(plan(&displays, &screens(&[("HDMI-1", 2)])), vec![("HDMI-1".into(), 2, false)]);
    }
}
