//! "Scan all wallpapers": starts each wallpaper hidden for a few seconds and judges what the
//! renderer prints, three at a time. Runs on background threads; the app polls `take_results`.

use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::types::{Compat, classify_compat};

/// How long each wallpaper gets before it counts as running fine.
const TEST_TIME: Duration = Duration::from_secs(5);

pub struct ScanItem {
    pub key: String,
    pub title: String,
    pub dir: PathBuf,
}

pub struct Scan {
    pub total: usize,
    scanned: AtomicUsize,
    abort: AtomicBool,
    finished: AtomicBool,
    /// Set when `linux-wallpaperengine` could not be started at all.
    missing_backend: AtomicBool,
    current: Mutex<String>,
    results: Mutex<Vec<(String, Compat, Vec<String>)>>,
}

impl Scan {
    pub fn start(items: Vec<ScanItem>, assets_dir: Option<String>, workers: usize) -> Arc<Scan> {
        let workers = workers.clamp(1, crate::types::MAX_SCAN_WORKERS);
        let scan = Arc::new(Scan {
            total: items.len(),
            scanned: AtomicUsize::new(0),
            abort: AtomicBool::new(false),
            finished: AtomicBool::new(items.is_empty()),
            missing_backend: AtomicBool::new(false),
            current: Mutex::new(String::new()),
            results: Mutex::new(Vec::new()),
        });
        let queue = Arc::new(Mutex::new(VecDeque::from(items)));
        let running = Arc::new(AtomicUsize::new(workers));
        for _ in 0..workers {
            let (scan, queue, running, assets_dir) = (scan.clone(), queue.clone(), running.clone(), assets_dir.clone());
            thread::spawn(move || {
                loop {
                    if scan.abort.load(Ordering::Relaxed) {
                        break;
                    }
                    let Some(item) = queue.lock().ok().and_then(|mut queue| queue.pop_front()) else { break };
                    if let Ok(mut current) = scan.current.lock() {
                        *current = item.title.clone();
                    }
                    match test_one(&item.dir, &scan.abort, assets_dir.as_deref()) {
                        Test::Done(status, errors) => {
                            if let Ok(mut results) = scan.results.lock() {
                                results.push((item.key, status, errors));
                            }
                            scan.scanned.fetch_add(1, Ordering::Relaxed);
                        }
                        Test::Aborted => break,
                        Test::NoBackend => {
                            scan.missing_backend.store(true, Ordering::Relaxed);
                            scan.abort.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                }
                if running.fetch_sub(1, Ordering::AcqRel) == 1 {
                    scan.finished.store(true, Ordering::Release);
                }
            });
        }
        scan
    }

    /// `(done, total, wallpaper being tested)`.
    pub fn progress(&self) -> (usize, usize, String) {
        let current = self.current.lock().map(|current| current.clone()).unwrap_or_default();
        (self.scanned.load(Ordering::Relaxed), self.total, current)
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    pub fn missing_backend(&self) -> bool {
        self.missing_backend.load(Ordering::Relaxed)
    }

    pub fn abort(&self) {
        self.abort.store(true, Ordering::Relaxed);
    }

    /// Results found since the last call.
    pub fn take_results(&self) -> Vec<(String, Compat, Vec<String>)> {
        self.results.lock().map(|mut results| std::mem::take(&mut *results)).unwrap_or_default()
    }
}

enum Test {
    Done(Compat, Vec<String>),
    Aborted,
    NoBackend,
}

fn test_one(dir: &PathBuf, abort: &AtomicBool, assets_dir: Option<&str>) -> Test {
    let mut command = Command::new("linux-wallpaperengine");
    if let Some(assets) = assets_dir {
        command.args(["--assets-dir", assets]);
    }
    let spawned = command
        .args(["--window", "0x0x1x1", "--silent", "--bg"])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = spawned else { return Test::NoBackend };

    let output = Arc::new(Mutex::new(String::new()));
    let reader = child.stderr.take().map(|stderr| {
        let output = output.clone();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Ok(mut output) = output.lock() {
                    output.push_str(&line);
                    output.push('\n');
                }
            }
        })
    });

    let started = Instant::now();
    let mut exited_early = false;
    while started.elapsed() < TEST_TIME {
        if abort.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Test::Aborted;
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            exited_early = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    // Give the reader a moment to pick up the last lines, but never wait for it: a renderer
    // that left a child process behind would keep the pipe open and stall the whole scan.
    if reader.is_some() {
        thread::sleep(Duration::from_millis(200));
    }
    let text = output.lock().map(|output| output.clone()).unwrap_or_default();
    let (status, errors) = classify_compat(&text, exited_early);
    Test::Done(status, errors)
}
