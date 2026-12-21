//! Wallpaper compatibility, judged the same way as jagrat7/linux-wallpaper-engine: from what
//! `linux-wallpaperengine` prints on stderr while it runs (or while a scan briefly starts it).

use serde::{Deserialize, Serialize};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compat {
    Perfect,
    Minor,
    Major,
    Broken,
    Unknown,
}

impl Compat {
    pub const ALL: [Compat; 5] = [Compat::Perfect, Compat::Minor, Compat::Major, Compat::Broken, Compat::Unknown];

    pub fn label(self) -> &'static str {
        match self {
            Compat::Perfect => "Perfect",
            Compat::Minor => "Minor Issues",
            Compat::Major => "Major Issues",
            Compat::Broken => "Broken",
            Compat::Unknown => "Unknown",
        }
    }

    /// Higher is worse. An automatic result only replaces a milder one.
    pub fn severity(self) -> u8 {
        match self {
            Compat::Unknown => 0,
            Compat::Perfect => 1,
            Compat::Minor => 2,
            Compat::Major => 3,
            Compat::Broken => 4,
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Compat::Perfect => theme::green(),
            Compat::Minor => 0xeab308,
            Compat::Major => 0xf97316,
            Compat::Broken => theme::red(),
            Compat::Unknown => theme::muted(),
        }
    }
}

/// What is known about one wallpaper, saved in `compatibility.json` by wallpaper key.
#[derive(Clone, Serialize, Deserialize)]
pub struct CompatRecord {
    pub status: Compat,
    /// The stderr lines behind an automatic result.
    #[serde(default)]
    pub errors: Vec<String>,
    /// Chosen by the user: automatic results never replace it.
    #[serde(default)]
    pub manual: bool,
    /// Unix time of the last test.
    #[serde(default)]
    pub tested: u64,
}

/// Harmless messages (Wayland compositors without window positioning) that are not problems.
const IGNORED: [&str; 2] = [
    "the platform does not provide the window position",
    "the platform does not support setting the window position",
];

/// "<first> ... <second>" in that order on one line.
fn in_order(line: &str, first: &str, second: &str) -> bool {
    line.find(first).is_some_and(|at| line[at + first.len()..].contains(second))
}

fn is_broken(line: &str) -> bool {
    ["segmentation fault", "segfault", "failed to initialize glfw", "cannot open display"]
        .iter()
        .any(|pattern| line.contains(pattern))
        || in_order(line, "glfw", "error")
        || in_order(line, "abort", "core dumped")
}

fn is_minor(line: &str) -> bool {
    [
        "missing texture",
        "missing shader",
        "missing material",
        "scenescript",
        "cannot find",
        "warning",
        "not supported",
        "failed to load",
    ]
    .iter()
    .any(|pattern| line.contains(pattern))
}

/// Judges the stderr output of a wallpaper. `exited_early` means the renderer quit by itself.
pub fn classify(stderr: &str, exited_early: bool) -> (Compat, Vec<String>) {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !IGNORED.iter().any(|pattern| line.to_lowercase().contains(pattern)))
        .collect();

    if let Some(line) = lines.iter().find(|line| is_broken(&line.to_lowercase())) {
        return (Compat::Broken, vec![line.to_string()]);
    }
    if exited_early {
        return (Compat::Broken, vec!["Process exited unexpectedly".to_string()]);
    }
    let minor: Vec<String> =
        lines.iter().filter(|line| is_minor(&line.to_lowercase())).map(|line| line.to_string()).collect();
    if minor.is_empty() { (Compat::Perfect, Vec::new()) } else { (Compat::Minor, minor) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_output_is_perfect() {
        assert_eq!(classify("Loading scene
ready", false).0, Compat::Perfect);
    }

    #[test]
    fn warnings_make_it_minor_and_are_listed() {
        let (status, errors) = classify("Text objects are not supported yet
fine", false);
        assert_eq!(status, Compat::Minor);
        assert_eq!(errors, vec!["Text objects are not supported yet"]);
    }

    #[test]
    fn crashes_are_broken_even_when_the_process_is_still_running() {
        assert_eq!(classify("Segmentation fault (core dumped)", false).0, Compat::Broken);
        assert_eq!(classify("GLFW Error 65544: boom", false).0, Compat::Broken);
    }

    #[test]
    fn quitting_by_itself_is_broken() {
        assert_eq!(classify("", true).0, Compat::Broken);
    }

    #[test]
    fn known_harmless_wayland_messages_are_ignored() {
        let output = "The platform does not provide the window position";
        assert_eq!(classify(output, false).0, Compat::Perfect);
    }
}
