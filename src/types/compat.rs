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

/// A wallpaper that has played this long without printing an error counts as working.
pub const CLEAN_RUN: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether a running wallpaper has earned a Perfect result: it is still running after
/// `CLEAN_RUN` and its renderer printed no error.
pub fn clean_run_passed(running_for: Option<std::time::Duration>, no_errors: bool) -> bool {
    no_errors && running_for.is_some_and(|time| time >= CLEAN_RUN)
}

/// Most wallpapers a scan tests at the same time.
pub const MAX_SCAN_WORKERS: usize = 8;

/// Whether a scan should test a wallpaper. `modified` is the Unix time its folder last changed.
/// Without a result it always does; a result chosen by hand never. With `only_new`, an
/// automatic result is kept until the wallpaper changes after it (an update from the Workshop);
/// without it every automatic result is tested again.
pub fn needs_test(record: Option<&CompatRecord>, modified: u64, only_new: bool) -> bool {
    match record {
        None => true,
        Some(record) if record.manual => false,
        Some(record) => !only_new || modified > record.tested,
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
    #[test]
    fn scans_test_only_what_is_new_or_changed_unless_overridden() {
        let record = |manual: bool, tested: u64| super::CompatRecord { status: super::Compat::Perfect, errors: Vec::new(), manual, tested };
        // Never tested: always.
        assert!(super::needs_test(None, 0, true));
        // Tested after its last change: skipped when only new ones are wanted, tested otherwise.
        assert!(!super::needs_test(Some(&record(false, 100)), 50, true));
        assert!(super::needs_test(Some(&record(false, 100)), 50, false));
        // Changed after the test (updated): tested again.
        assert!(super::needs_test(Some(&record(false, 100)), 150, true));
        // A status chosen by hand is never overwritten.
        assert!(!super::needs_test(Some(&record(true, 100)), 150, false));
    }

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

    #[test]
    fn a_long_clean_run_counts_as_working() {
        use std::time::Duration;
        assert!(clean_run_passed(Some(Duration::from_secs(30)), true));
        assert!(!clean_run_passed(Some(Duration::from_secs(29)), true));
        assert!(!clean_run_passed(Some(Duration::from_secs(300)), false));
        assert!(!clean_run_passed(None, true));
    }
}
