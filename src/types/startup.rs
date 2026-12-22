use serde::{Deserialize, Serialize};

/// What the app starts playing when it launches.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupMode {
    /// Leave the desktop as it is.
    Nothing,
    /// What was applied the last time.
    Last,
    /// A random installed wallpaper.
    Random,
    /// The wallpaper or playlist picked with "Start with this at launch".
    Chosen,
}

impl StartupMode {
    pub const ALL: [StartupMode; 4] = [StartupMode::Nothing, StartupMode::Last, StartupMode::Random, StartupMode::Chosen];

    pub fn label(self) -> &'static str {
        match self {
            StartupMode::Nothing => "Nothing",
            StartupMode::Last => "Last wallpaper or playlist",
            StartupMode::Random => "Random wallpaper",
            StartupMode::Chosen => "Chosen wallpaper or playlist",
        }
    }
}

/// A wallpaper (by key) or a playlist (by name), written as one string so it fits in a settings file.
#[derive(Debug, PartialEq)]
pub enum Pick<'a> {
    Wallpaper(&'a str),
    Playlist(&'a str),
}

impl Pick<'_> {
    pub fn text(&self) -> String {
        match self {
            Pick::Wallpaper(key) => format!("wallpaper:{key}"),
            Pick::Playlist(name) => format!("playlist:{name}"),
        }
    }
}

pub fn parse_pick(text: &str) -> Option<Pick<'_>> {
    match text.split_once(':')? {
        ("wallpaper", key) if !key.is_empty() => Some(Pick::Wallpaper(key)),
        ("playlist", name) if !name.is_empty() => Some(Pick::Playlist(name)),
        _ => None,
    }
}

/// What was applied last, saved in `last.json`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LastApplied {
    /// See `Pick::text`; empty when nothing was applied yet.
    pub pick: String,
    /// It was applied to every monitor.
    pub all: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_round_trip_even_with_colons_in_the_name() {
        for pick in [Pick::Wallpaper("123456"), Pick::Playlist("Night: chill")] {
            assert_eq!(parse_pick(&pick.text()), Some(pick));
        }
        assert_eq!(parse_pick(""), None);
        assert_eq!(parse_pick("wallpaper:"), None);
        assert_eq!(parse_pick("other:x"), None);
    }
}
