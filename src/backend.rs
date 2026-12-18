//! Runs the external `linux-wallpaperengine` renderer.

use std::{
    io,
    path::Path,
    process::{Child, Command},
};

#[derive(Default)]
pub struct Backend {
    child: Option<Child>,
}

impl Backend {
    /// Starts the renderer on one monitor, replacing any running one.
    pub fn start(&mut self, screen: &str, dir: &Path, options: &[String]) -> io::Result<()> {
        self.stop();
        self.child = Some(
            Command::new("linux-wallpaperengine")
                .args(["--screen-root", screen])
                .args(options)
                .arg("--bg")
                .arg(dir)
                .spawn()?,
        );
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
