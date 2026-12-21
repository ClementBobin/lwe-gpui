//! Lights up RGB hardware (keyboards, fans, RAM...) in the main color of the wallpaper, through
//! the OpenRGB SDK server. OpenRGB must be running with its server started.
//!
//! The network work happens on its own thread, so the window never waits for it.

use std::{
    net::ToSocketAddrs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use openrgb2::{Color, ControllerGroup, OpenRgbClient};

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

struct Job {
    host: String,
    port: u16,
    preview: PathBuf,
}

/// The LED worker: send it a wallpaper preview and it sets every device to its color.
pub struct Leds {
    jobs: Sender<Job>,
    status: Arc<Mutex<String>>,
}

impl Leds {
    pub fn start() -> Self {
        let (jobs, receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(String::new()));
        let shared = status.clone();
        thread::spawn(move || worker(receiver, shared));
        Self { jobs, status }
    }

    pub fn send(&self, host: &str, port: u16, preview: PathBuf) {
        let _ = self.jobs.send(Job { host: host.to_string(), port, preview });
    }

    /// What the last attempt did, for the Settings page.
    pub fn status(&self) -> String {
        self.status.lock().map(|status| status.clone()).unwrap_or_default()
    }
}

fn worker(jobs: Receiver<Job>, status: Arc<Mutex<String>>) {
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
    while let Ok(mut job) = jobs.recv() {
        // Only the newest wallpaper matters when several arrive together.
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let result = image_color(&job.preview).and_then(|color| {
            runtime.block_on(apply(&mut link, &job.host, job.port, color)).map(|devices| (devices, color))
        });
        match result {
            Ok((devices, [r, g, b])) => say(format!("{devices} device(s) set to #{r:02x}{g:02x}{b:02x}")),
            Err(error) => {
                link = None;
                say(error);
            }
        }
    }
}

/// Connects when needed and sets every controllable device to `color`. Returns how many it did.
async fn apply(link: &mut Option<(String, ControllerGroup)>, host: &str, port: u16, [r, g, b]: [u8; 3]) -> Result<usize, String> {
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
    let Some((_, controllers)) = link.as_ref() else { return Ok(0) };
    let mut done = 0;
    for controller in controllers.iter() {
        // Devices without a direct mode cannot be set from outside; skip them.
        if controller.set_controllable_mode().await.is_err() {
            continue;
        }
        if controller.set_leds(vec![Color::new(r, g, b); controller.num_leds()]).await.is_ok() {
            done += 1;
        }
    }
    if done == 0 {
        return Err("OpenRGB has no device that can be set from here".into());
    }
    Ok(done)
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
