//! Lights up RGB hardware (keyboards, fans, RAM...) in the main color of the wallpaper, through
//! the OpenRGB SDK server. OpenRGB must be running with its server started.
//!
//! The network work happens on its own thread, so the window never waits for it.

use std::{
    net::ToSocketAddrs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Instant,
};

use openrgb2::{Color, ControllerGroup, DeviceType, OpenRgbClient};

use crate::system::keyboard_layout;
use crate::types::led::{DeviceConfig, KeyPattern, Mode, Place};

use crate::system::ambilight::{self, Capture, Layout, Monitor};

/// The color a wallpaper is known by: its most vivid one, at full brightness.
///
/// Every pixel counts in proportion to how saturated and bright it is, so a colorful subject wins
/// over a gray or black background. `None` for an image with nothing but black.
pub fn dominant_color(pixels: impl IntoIterator<Item = [u8; 3]>) -> Option<[u8; 3]> {
    let (mut total, mut sum) = (0f64, [0f64; 3]);
    for pixel in pixels {
        let [r, g, b] = pixel.map(f64::from);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let saturation = if max > 0. { (max - min) / max } else { 0. };
        let weight = saturation * (max / 255.) + 0.01;
        total += weight;
        for (sum, channel) in sum.iter_mut().zip([r, g, b]) {
            *sum += channel * weight;
        }
    }
    let average = sum.map(|channel| channel / total.max(f64::MIN_POSITIVE));
    let max = average.iter().cloned().fold(0., f64::max);
    if max < 1. {
        return None;
    }
    Some(average.map(|channel| (channel * 255. / max).round() as u8))
}

/// `dominant_color` of an image file (the first frame of a GIF).
pub fn image_color(path: &Path) -> Result<[u8; 3], String> {
    let image = image::open(path).map_err(|error| format!("cannot read the preview: {error}"))?;
    let small = image.thumbnail(48, 48).to_rgb8();
    dominant_color(small.pixels().map(|pixel| pixel.0)).ok_or_else(|| "the preview is all black".to_string())
}

/// What the LEDs should show.
enum Show {
    /// The main color of a wallpaper preview.
    Preview(PathBuf),
    /// The edges of a monitor, continuously.
    Screen(Monitor, Layout),
    Nothing,
}

struct Job {
    host: String,
    port: u16,
    show: Show,
    config: DeviceConfig,
}

/// The LED worker: it shows a wallpaper color, or follows the screen (Ambilight).
pub struct Leds {
    jobs: Sender<Job>,
    status: Arc<Mutex<String>>,
    /// Device names seen on the server, for the Displays page.
    devices: Arc<Mutex<Vec<String>>>,
}

impl Leds {
    pub fn start() -> Self {
        let (jobs, receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(String::new()));
        let shared = status.clone();
        let devices = Arc::new(Mutex::new(Vec::new()));
        let found = devices.clone();
        thread::spawn(move || worker(receiver, shared, found));
        Self { jobs, status, devices }
    }

    pub fn send(&self, host: &str, port: u16, preview: PathBuf, config: DeviceConfig) {
        self.ask(host, port, Show::Preview(preview), config);
    }

    pub fn follow(&self, host: &str, port: u16, monitor: Monitor, layout: Layout, config: DeviceConfig) {
        self.ask(host, port, Show::Screen(monitor, layout), config);
    }

    /// Stops following the screen. The LEDs keep their last colors.
    pub fn stop(&self) {
        self.ask("", 0, Show::Nothing, DeviceConfig::default());
    }

    fn ask(&self, host: &str, port: u16, show: Show, config: DeviceConfig) {
        let _ = self.jobs.send(Job { host: host.to_string(), port, show, config });
    }

    pub fn devices(&self) -> Vec<String> {
        self.devices.lock().map(|d| d.clone()).unwrap_or_default()
    }

    /// What the last attempt did, for the Settings page.
    pub fn status(&self) -> String {
        self.status.lock().map(|status| status.clone()).unwrap_or_default()
    }
}

fn worker(jobs: Receiver<Job>, status: Arc<Mutex<String>>, found: Arc<Mutex<Vec<String>>>) {
    let say = |text: String| {
        if let Ok(mut status) = status.lock() {
            *status = text;
        }
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return say("could not start the LED worker".into());
    };
    // The open connection and the server it goes to.
    let mut link: Option<(String, ControllerGroup)> = None;
    // A job that arrived while following the screen, to do next.
    let mut pending = None;
    loop {
        let Some(mut job) = pending.take().or_else(|| jobs.recv().ok()) else { return };
        // Only the newest request matters when several arrive together.
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let result = match &job.show {
            Show::Preview(preview) => image_color(preview).and_then(|[r, g, b]| {
                let devices = runtime.block_on(apply(&mut link, &job.host, job.port, [r, g, b], &job.config))?;
                say(format!("{devices} device(s) set to #{r:02x}{g:02x}{b:02x}"));
                Ok(())
            }),
            Show::Screen(monitor, layout) => {
                follow(&runtime, &mut link, &job, monitor, *layout, &jobs, &say, &found).map(|next| pending = next)
            }
            Show::Nothing => {
                say(String::new());
                Ok(())
            }
        };
        if let Err(error) = result {
            link = None;
            // Ambilight tries again by itself until another job arrives.
            if matches!(job.show, Show::Screen(..)) {
                say(format!("{error}. Retrying..."));
                match jobs.recv_timeout(std::time::Duration::from_secs(3)) {
                    Ok(next) => pending = Some(next),
                    Err(mpsc::RecvTimeoutError::Timeout) => pending = Some(job),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            } else {
                say(error);
            }
        }
    }
}

/// Follows the screen until another job arrives, which is returned.
fn follow(
    runtime: &tokio::runtime::Runtime,
    link: &mut Option<(String, ControllerGroup)>,
    job: &Job,
    monitor: &Monitor,
    layout: Layout,
    jobs: &Receiver<Job>,
    say: &impl Fn(String),
    found: &Mutex<Vec<String>>,
) -> Result<Option<Job>, String> {
    let mut capture = if job.config.mode.needs_screen() { Some(Capture::open(monitor)?) } else { None };
    runtime.block_on(connect(link, &job.host, job.port))?;
    let Some((_, controllers)) = link.as_ref() else { return Ok(None) };
    if let Ok(mut names) = found.lock() {
        *names = controllers.iter().map(|c| c.name().to_string()).collect();
    }
    let mut devices = Vec::new();
    for controller in controllers.iter() {
        if job.config.places.get(controller.name()) == Some(&Place::Off) {
            continue;
        }
        if runtime.block_on(controller.set_controllable_mode()).is_ok() && controller.num_leds() > 0 {
            devices.push((controller, Vec::new()));
        }
    }
    if devices.is_empty() {
        return Err("OpenRGB has no device that can be set from here".into());
    }
    say(format!("Ambilight follows {} on {} device(s)", monitor.name, devices.len()));
    loop {
        match jobs.try_recv() {
            Ok(next) => return Ok(Some(next)),
            Err(TryRecvError::Disconnected) => return Ok(None),
            Err(TryRecvError::Empty) => {}
        }
        let started = Instant::now();
        let picture = match capture.as_mut() {
            Some(capture) => capture.grab()?,
            None => ambilight::Picture { pixels: Vec::new() },
        };
        for (controller, shown) in &mut devices {
            let count = controller.num_leds();
            let place = job.config.places.get(controller.name()).copied().unwrap_or_default();
            let along = |i: usize| (i as f32 + 0.5) / count as f32;
            let config = &job.config;
            let keyboard = controller.device_type() == DeviceType::Keyboard;
            let names: Vec<String> = controller.led_iter().map(|led| led.name().to_string()).collect();
            let edge = |x, y| ambilight::at_point(&picture, x, y);
            let zone = |i: usize| match place {
                Place::Top => edge(along(i), 0.05),
                Place::Bottom => edge(along(i), 0.95),
                Place::Left => edge(0.05, 1. - along(i)),
                Place::Right => edge(0.95, 1. - along(i)),
                _ => edge(along(i), 0.5),
            };
            let target: Vec<[u8; 3]> = match config.mode {
                Mode::Single => vec![hex(&config.color).unwrap_or_default(); count],
                Mode::Outside => ambilight::colors(&picture, count, layout, monitor.width, monitor.height),
                Mode::Pattern => (0..count).map(|i| key_color(config, names.get(i).map_or("", String::as_str), along(i))).collect(),
                Mode::Zone => (0..count).map(zone).collect(),
                Mode::Whole => (0..count).map(|i| {
                    let (x, y) = names.get(i).filter(|_| keyboard).and_then(|n| keyboard_layout::position(n)).unwrap_or((along(i), 0.5));
                    edge(x, y)
                }).collect(),
            };
            let before = shown.clone();
            ambilight::smooth(shown, &target);
            // A still picture needs no traffic.
            if *shown != before {
                let leds: Vec<Color> = shown.iter().map(|&[r, g, b]| Color::new(r, g, b)).collect();
                runtime.block_on(controller.set_leds(leds)).map_err(|error| format!("OpenRGB stopped: {error}"))?;
            }
        }
        thread::sleep(ambilight::FRAME.saturating_sub(started.elapsed()));
    }
}

/// Connects to the server, unless already connected to it.
async fn connect(link: &mut Option<(String, ControllerGroup)>, host: &str, port: u16) -> Result<(), String> {
    let server = format!("{host}:{port}");
    if link.as_ref().is_none_or(|(open, _)| *open != server) {
        let address = server
            .to_socket_addrs()
            .map_err(|error| format!("bad OpenRGB address {server}: {error}"))?
            .next()
            .ok_or_else(|| format!("bad OpenRGB address {server}"))?;
        let client = OpenRgbClient::connect_to(address, 6)
            .await
            .map_err(|error| format!("cannot reach OpenRGB at {server} (is its SDK server started?): {error}"))?;
        let controllers = client.get_all_controllers().await.map_err(|error| error.to_string())?;
        *link = Some((server, controllers));
    }
    Ok(())
}

/// Connects when needed and sets every controllable device to `color`. Returns how many it did.
async fn apply(link: &mut Option<(String, ControllerGroup)>, host: &str, port: u16, [r, g, b]: [u8; 3], config: &DeviceConfig) -> Result<usize, String> {
    connect(link, host, port).await?;
    let Some((_, controllers)) = link.as_ref() else { return Ok(0) };
    let mut done = 0;
    for controller in controllers.iter() {
        // Devices without a direct mode cannot be set from outside; skip them.
        if controller.set_controllable_mode().await.is_err() {
            continue;
        }
        if config.places.get(controller.name()) == Some(&Place::Off) {
            continue;
        }
        let count = controller.num_leds();
        let colors: Vec<Color> = if controller.device_type() == DeviceType::Keyboard {
            controller.led_iter().map(|led| {
                let [r, g, b] = config.keys.get(keyboard_layout::short_name(led.name())).and_then(|c| hex(c)).unwrap_or([r, g, b]);
                Color::new(r, g, b)
            }).collect()
        } else {
            vec![Color::new(r, g, b); count]
        };
        if controller.set_leds(colors).await.is_ok() {
            done += 1;
        }
    }
    if done == 0 {
        return Err("OpenRGB has no device that can be set from here".into());
    }
    Ok(done)
}

pub fn hex(color: &str) -> Option<[u8; 3]> {
    let [_, r, g, b] = u32::from_str_radix(color.trim_start_matches('#'), 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// One key: its own color if set, else the pattern. `along` places keys with an unknown name.
fn key_color(config: &DeviceConfig, led: &str, along: f32) -> [u8; 3] {
    if let Some(own) = config.keys.get(keyboard_layout::short_name(led)).and_then(|c| hex(c)) {
        return own;
    }
    let (x, y) = keyboard_layout::position(led).unwrap_or((along, 0.5));
    let h = match config.pattern { KeyPattern::Rainbow => x, KeyPattern::Rows => y };
    [0., 2. / 3., 1. / 3.].map(|shift| (((((h + shift).fract() * 6.) - 3.).abs() - 1.).clamp(0., 1.) * 255.) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colorful_subject_beats_a_gray_background() {
        let mut pixels = vec![[90, 90, 90]; 900];
        pixels.extend(vec![[200, 30, 20]; 100]);
        let [r, g, b] = dominant_color(pixels).unwrap();
        assert!(r > 240 && g < 80 && b < 80, "got {r} {g} {b}");
    }

    #[test]
    fn the_color_is_brought_to_full_brightness() {
        let [r, g, b] = dominant_color(vec![[0, 40, 20]; 50]).unwrap();
        assert_eq!((r, g), (0, 255));
        assert_eq!(b, 128);
    }

    #[test]
    fn black_has_no_color() {
        assert_eq!(dominant_color(vec![[0, 0, 0]; 10]), None);
        assert_eq!(dominant_color(Vec::new()), None);
    }

    #[test]
    fn reads_a_preview_image() {
        let path = std::env::temp_dir().join(format!("lwe-led-{}.png", std::process::id()));
        image::RgbImage::from_pixel(8, 8, image::Rgb([10, 200, 10])).save(&path).unwrap();
        assert_eq!(image_color(&path), Ok([13, 255, 13]));
        let _ = std::fs::remove_file(path);
        assert!(image_color(Path::new("/no/such/file.png")).is_err());
    }
}
