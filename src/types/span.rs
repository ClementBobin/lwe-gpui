use serde::{Deserialize, Serialize};

/// Monitors that can share one stretched wallpaper, saved in `settings.json`.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayGroup {
    pub monitors: Vec<String>,
}

impl DisplayGroup {
    pub fn label(&self) -> String {
        self.monitors.join(" + ")
    }
}

/// One renderer process to run.
#[derive(Debug, PartialEq)]
pub struct Job {
    /// Names the process in the backend: the monitor, or the monitors of a span joined with
    /// commas (which is also what `--screen-span` takes).
    pub key: String,
    pub screens: Vec<String>,
    pub wallpaper: usize,
    pub silent: bool,
}

/// Turns what each monitor should play (see `audio::plan`) into renderer processes.
///
/// A span group becomes one process when every monitor of it plays the same wallpaper;
/// otherwise its monitors are run one by one, as if it did not exist.
pub fn jobs(plan: &[(String, usize, bool)], spans: &[Vec<String>]) -> Vec<Job> {
    let find = |name: &str| plan.iter().find(|(monitor, _, _)| monitor == name);
    let mut done: Vec<&str> = Vec::new();
    let mut jobs = Vec::new();
    for (name, wallpaper, silent) in plan {
        if done.contains(&name.as_str()) {
            continue;
        }
        let group = spans
            .iter()
            .find(|group| group.len() >= 2 && group.contains(name))
            .filter(|group| group.iter().all(|member| find(member).is_some_and(|(_, w, _)| w == wallpaper)));
        match group {
            Some(group) => {
                done.extend(group.iter().map(String::as_str));
                // Silent only when another monitor already plays this wallpaper's sound.
                let silent = group.iter().all(|member| find(member).is_some_and(|(_, _, silent)| *silent));
                jobs.push(Job { key: group.join(","), screens: group.clone(), wallpaper: *wallpaper, silent });
            }
            None => jobs.push(Job { key: name.clone(), screens: vec![name.clone()], wallpaper: *wallpaper, silent: *silent }),
        }
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(list: &[(&str, usize, bool)]) -> Vec<(String, usize, bool)> {
        list.iter().map(|&(name, wallpaper, silent)| (name.to_string(), wallpaper, silent)).collect()
    }

    fn span(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_span_is_one_process_for_all_its_monitors() {
        let jobs = jobs(&plan(&[("DP-1", 4, false), ("DP-2", 4, true), ("HDMI-1", 7, false)]), &[span(&["DP-1", "DP-2"])]);
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].key, "DP-1,DP-2");
        assert_eq!(jobs[0].screens, span(&["DP-1", "DP-2"]));
        assert!(!jobs[0].silent, "the span keeps the sound its first monitor had");
        assert_eq!(jobs[1].key, "HDMI-1");
    }

    #[test]
    fn a_span_whose_monitors_differ_runs_monitor_by_monitor() {
        let jobs = jobs(&plan(&[("DP-1", 4, false), ("DP-2", 5, false)]), &[span(&["DP-1", "DP-2"])]);
        assert_eq!(jobs.iter().map(|job| job.key.as_str()).collect::<Vec<_>>(), ["DP-1", "DP-2"]);
    }

    #[test]
    fn a_span_with_a_missing_monitor_runs_monitor_by_monitor() {
        let jobs = jobs(&plan(&[("DP-1", 4, false)]), &[span(&["DP-1", "DP-2"])]);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].key, "DP-1");
    }

    #[test]
    fn a_span_is_silent_when_another_monitor_owns_the_sound() {
        let jobs = jobs(&plan(&[("HDMI-1", 4, false), ("DP-1", 4, true), ("DP-2", 4, true)]), &[span(&["DP-1", "DP-2"])]);
        assert!(jobs.iter().find(|job| job.key == "DP-1,DP-2").unwrap().silent);
        assert!(!jobs.iter().find(|job| job.key == "HDMI-1").unwrap().silent);
    }
}
