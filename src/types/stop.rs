//! What the Stop button of the status bar takes down next.

/// The monitors to stop, given what plays (`screens`, oldest first), the stretched groups and
/// the monitors of the running playlist (empty without one).
///
/// That is the monitor that got its wallpaper last. A stretched wallpaper is one renderer, so
/// it goes as a whole, and so does a playlist: stopping only one of its monitors would have the
/// next rotation start it again.
pub fn latest_to_stop(screens: &[(String, usize)], spans: &[Vec<String>], playlist: &[String]) -> Vec<String> {
    let Some((latest, _)) = screens.last() else { return Vec::new() };
    if playlist.contains(latest) {
        return playlist.to_vec();
    }
    spans.iter().find(|group| group.contains(latest)).cloned().unwrap_or_else(|| vec![latest.clone()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    fn screens(list: &[&str]) -> Vec<(String, usize)> {
        list.iter().map(|name| (name.to_string(), 0)).collect()
    }

    #[test]
    fn pressing_again_walks_back_until_nothing_plays() {
        let mut playing = screens(&["DP-1", "DP-2", "HDMI-1"]);
        let mut order = Vec::new();
        loop {
            let next = latest_to_stop(&playing, &[], &[]);
            if next.is_empty() {
                break;
            }
            playing.retain(|(screen, _)| !next.contains(screen));
            order.extend(next);
        }
        assert_eq!(order, names(&["HDMI-1", "DP-2", "DP-1"]));
    }

    #[test]
    fn stretched_wallpapers_and_playlists_stop_as_a_whole() {
        let playing = screens(&["HDMI-1", "DP-1", "DP-2"]);
        let pair = names(&["DP-1", "DP-2"]);
        assert_eq!(latest_to_stop(&playing, std::slice::from_ref(&pair), &[]), pair);
        assert_eq!(latest_to_stop(&playing, &[], &pair), pair);
    }
}
