//! Runs the external `linux-wallpaperengine` renderer, one process per monitor, and keeps
//! their output for the log viewer.

use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Lines kept for the log viewer; the oldest are dropped.
const MAX_LOG_LINES: usize = 3000;

/// One line of renderer output.
#[derive(Clone)]
pub struct LogLine {
    pub screen: String,
    pub is_error: bool,
    pub text: String,
}

/// How long the old renderer stays up while the new one loads.
pub(crate) const HANDOVER: Duration = Duration::from_secs(2);
/// A renderer started while paused runs this long before it is frozen, so it has a picture.
const WARMUP: Duration = Duration::from_secs(3);

fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn take(slot: &Mutex<Option<Child>>) -> Option<Child> {
    slot.lock().ok().and_then(|mut child| child.take())
}

struct Instance {
    child: Child,
    /// The renderer being replaced, until the handover is over.
    previous: Arc<Mutex<Option<Child>>>,
    /// The full command line; a different one means the process must be restarted.
    command: String,
    /// Frozen with SIGSTOP.
    paused: bool,
    /// Not to be frozen before this.
    freeze_after: Instant,
    /// When the process was started.
    started: Instant,
}

#[derive(Default)]
pub struct Backend {
    instances: HashMap<String, Instance>,
    /// What `set_paused` was last told.
    paused: bool,
    logs: Arc<Mutex<Vec<LogLine>>>,
}

fn pump(stream: impl io::Read + Send + 'static, screen: String, is_error: bool, logs: Arc<Mutex<Vec<LogLine>>>) {
    thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let Ok(mut logs) = logs.lock() else { return };
            if logs.len() >= MAX_LOG_LINES {
                logs.drain(..MAX_LOG_LINES / 10);
            }
            logs.push(LogLine { screen: screen.clone(), is_error, text: line });
        }
    });
}

impl Backend {
    /// Makes sure the renderer called `screen` runs exactly this wallpaper with these options.
    /// `screen` is a monitor name, or several names joined with commas for one wallpaper
    /// stretched across them (`--screen-span`).
    /// Does nothing when it already does; restarts it when anything differs or it has exited.
    /// With `capture`, a newly started renderer saves one of its first frames to that file.
    pub fn ensure(&mut self, screen: &str, dir: &Path, options: &[String], capture: Option<&Path>) -> io::Result<()> {
        // In window mode (`--window` among the options) the renderer opens its own window,
        // so it is not tied to a monitor with `--screen-root`.
        let windowed = options.iter().any(|option| option == "--window");
        let target: Vec<&str> = match (windowed, screen.contains(',')) {
            (true, _) => Vec::new(),
            (false, true) => vec!["--screen-span", screen],
            (false, false) => vec!["--screen-root", screen],
        };
        let command = format!(
            "linux-wallpaperengine {} {} --bg {}",
            target.join(" "),
            options.join(" "),
            dir.display()
        );
        if let Some(instance) = self.instances.get_mut(screen) {
            let alive = matches!(instance.child.try_wait(), Ok(None));
            if alive && instance.command == command {
                return Ok(());
            }
        }
        if let Ok(mut logs) = self.logs.lock() {
            logs.retain(|line| line.screen != screen);
        }
        let mut spawn = Command::new("linux-wallpaperengine");
        spawn.args(&target).args(options);
        if let Some(path) = capture {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            // An old file would pass for this wallpaper's frame.
            let _ = std::fs::remove_file(path);
            spawn.arg("--screenshot").arg(path).args(["--screenshot-delay", "5"]);
        }
        let mut child = spawn
            .arg("--bg")
            .arg(dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(stdout) = child.stdout.take() {
            pump(stdout, screen.to_string(), false, self.logs.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            pump(stderr, screen.to_string(), true, self.logs.clone());
        }
        // The new renderer is started before the old one ends, so the desktop is never empty.
        let mut replaced = None;
        if let Some(old) = self.instances.remove(screen) {
            if let Some(older) = take(&old.previous) {
                end(older);
            }
            replaced = Some(old.child);
        }
        let previous = Arc::new(Mutex::new(replaced));
        let slot = previous.clone();
        thread::spawn(move || {
            thread::sleep(HANDOVER);
            if let Some(old) = take(&slot) {
                end(old);
            }
        });
        self.instances.insert(screen.to_string(), Instance {
            child,
            previous,
            command,
            paused: false,
            freeze_after: if self.paused { Instant::now() + WARMUP } else { Instant::now() },
            started: Instant::now(),
        });
        Ok(())
    }

    /// Freezes (SIGSTOP) or resumes (SIGCONT) every renderer. A frozen renderer draws nothing
    /// and uses no CPU or GPU time; its last frame stays on screen.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        for instance in self.instances.values_mut() {
            if instance.paused != paused && (!paused || Instant::now() >= instance.freeze_after) {
                let signal = if paused { "-STOP" } else { "-CONT" };
                let sent = Command::new("kill").arg(signal).arg(instance.child.id().to_string()).status();
                instance.paused = sent.is_ok_and(|status| status.success()) == paused;
            }
        }
    }

    /// True when the renderer on `screen` quit by itself (it crashed or refused the wallpaper).
    pub fn has_exited(&mut self, screen: &str) -> bool {
        self.instances.get_mut(screen).is_some_and(|instance| matches!(instance.child.try_wait(), Ok(Some(_))))
    }

    /// How long the renderer called `screen` has been running; `None` when it is not running.
    pub fn running_for(&mut self, screen: &str) -> Option<Duration> {
        let instance = self.instances.get_mut(screen)?;
        matches!(instance.child.try_wait(), Ok(None)).then(|| instance.started.elapsed())
    }

    pub fn stop_screen(&mut self, screen: &str) {
        if let Some(instance) = self.instances.remove(screen) {
            if let Some(old) = take(&instance.previous) {
                end(old);
            }
            end(instance.child);
        }
    }

    /// Stops every renderer whose monitor is not in `screens`.
    pub fn retain(&mut self, screens: &[String]) {
        let gone: Vec<String> = self.instances.keys().filter(|name| !screens.contains(name)).cloned().collect();
        for name in gone {
            self.stop_screen(&name);
        }
    }

    /// The command line of the renderer on `screen` (empty when none was started).
    pub fn command_for(&self, screen: &str) -> String {
        self.instances.get(screen).map(|instance| instance.command.clone()).unwrap_or_default()
    }

    /// The output of the renderer on `screen`, oldest line first.
    pub fn log_lines_for(&self, screen: &str) -> Vec<LogLine> {
        self.logs
            .lock()
            .map(|logs| logs.iter().filter(|line| line.screen == screen).cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    /// A fake renderer that records how it was started and then stays alive.
    fn install_fake_renderer(dir: &Path) {
        let script = dir.join("linux-wallpaperengine");
        fs::write(&script, "#!/bin/sh\necho \"$@\" >> \"$FAKE_LOG\"\necho started\nsleep 30\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn ensure_restarts_only_when_the_command_changes() {
        let dir = std::env::temp_dir().join(format!("lwe-fake-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        install_fake_renderer(&dir);
        let log = dir.join("starts.log");
        // Safe here: this is the only test that touches the environment.
        unsafe {
            std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()));
            std::env::set_var("FAKE_LOG", &log);
        }

        let mut backend = Backend::default();
        let wallpaper = Path::new("/tmp/wallpaper-1");
        let loud = vec!["--volume".to_string(), "80".to_string()];
        let silent = vec!["--volume".to_string(), "80".to_string(), "--silent".to_string()];
        let starts = || fs::read_to_string(&log).map(|log| log.lines().count()).unwrap_or(0);
        let settle = || std::thread::sleep(Duration::from_millis(300));

        backend.ensure("DP-1", wallpaper, &loud, None).unwrap();
        backend.ensure("HDMI-1", wallpaper, &silent, None).unwrap();
        settle();
        assert_eq!(starts(), 2, "one process per monitor");

        backend.ensure("DP-1", wallpaper, &loud, None).unwrap();
        backend.ensure("HDMI-1", wallpaper, &silent, None).unwrap();
        settle();
        assert_eq!(starts(), 2, "same command: nothing restarts");

        backend.ensure("DP-1", wallpaper, &silent, None).unwrap();
        settle();
        assert_eq!(starts(), 3, "a changed option restarts only that monitor");
        assert!(backend.command_for("DP-1").contains("--silent"));
        assert_eq!(backend.log_lines_for("HDMI-1").len(), 1, "logs are kept per monitor");

        backend.ensure("DP-1,DP-2", wallpaper, &loud, None).unwrap();
        assert!(backend.command_for("DP-1,DP-2").contains("--screen-span DP-1,DP-2 "), "a key with commas spans");
        backend.retain(&["HDMI-1".to_string()]);
        assert!(backend.command_for("DP-1").is_empty(), "monitors not in the list are stopped");
        assert!(!backend.command_for("HDMI-1").is_empty());

        backend.set_paused(true);
        let state = |backend: &Backend, screen: &str| {
            let pid = backend.instances[screen].child.id();
            fs::read_to_string(format!("/proc/{pid}/stat")).unwrap().rsplit(") ").next().unwrap().chars().next().unwrap()
        };
        settle();
        assert_eq!(state(&backend, "HDMI-1"), 'T', "paused renderers are stopped");
        backend.set_paused(false);
        settle();
        assert_ne!(state(&backend, "HDMI-1"), 'T', "resumed renderers run again");
        backend.retain(&[]);
        let _ = fs::remove_dir_all(&dir);
    }
}
