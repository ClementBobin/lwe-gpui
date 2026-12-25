//! Runs a transition around a playlist's wallpaper change:
//! read the old still, cover the monitors with it, change the wallpaper underneath, wait until
//! the new renderer has drawn, animate the still away.

use std::{
    process::Command,
    sync::OnceLock,
    time::{Duration, Instant},
};

use gpui::Context;

use super::{Transition, capture, frame_path, overlay};
use crate::{app::Shell, backend::HANDOVER, types::PlaylistOverrides};

/// What the running playlist adds to the renderers of its monitors.
#[derive(Clone)]
pub(crate) struct PlaylistLayer {
    pub monitors: Vec<String>,
    pub overrides: PlaylistOverrides,
    pub transition: Transition,
    pub ms: u32,
}

#[derive(Default)]
pub(crate) struct TransitionState {
    /// A transition is in progress; further steps wait.
    pub busy: bool,
    /// Counts the changes the user makes by hand; one of them ends a transition at once.
    pub manual: u64,
}

/// Time for the overlay to be on screen before the renderer underneath is replaced.
const COVER: Duration = Duration::from_millis(200);
/// Longest wait for the new renderer's first frame.
const NEW_FRAME_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);

/// Why transitions cannot be drawn here, or `None` when they can.
pub(crate) fn unavailable() -> Option<&'static str> {
    static FOUND: OnceLock<Option<&'static str>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Some("Transitions need a Wayland session.");
        }
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase();
        if desktop.contains("KDE") || desktop.contains("GNOME") {
            return Some("Transitions are not available on KDE Plasma or GNOME.");
        }
        let help = Command::new("linux-wallpaperengine").arg("--help").output();
        let has_layer = help.is_ok_and(|out| {
            [out.stdout, out.stderr].iter().any(|text| String::from_utf8_lossy(text).contains("--layer"))
        });
        (!has_layer).then_some("Transitions need a linux-wallpaperengine with the --layer option.")
    })
}

impl Shell {
    /// Changes the wallpaper with the playlist's transition. `change` does the actual switch;
    /// it runs right away when there is nothing to animate.
    pub(crate) fn with_transition(&mut self, change: impl FnOnce(&mut Shell) + 'static, cx: &mut Context<Self>) {
        let layer = self.layer.clone().filter(|layer| {
            layer.transition.uses_overlay() && unavailable().is_none() && self.displays_real && !self.settings.window_mode
        });
        // Every monitor of the playlist needs a still of what it shows now.
        let stills: Vec<_> = layer
            .iter()
            .flat_map(|layer| &layer.monitors)
            .map(|monitor| (monitor.clone(), frame_path(&self.renderer_key(monitor))))
            .collect();
        let Some(layer) = layer.filter(|_| !stills.is_empty() && stills.iter().all(|(_, path)| path.exists())) else {
            change(self);
            return;
        };
        let roll = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as usize);
        let transition = layer.transition.resolve(roll);
        let duration = Duration::from_millis(u64::from(if transition == Transition::NoneNoFlicker { 0 } else { layer.ms }));
        let manual = self.transitions.manual;
        self.transitions.busy = true;

        cx.spawn(async move |this, cx| {
            let read = stills.clone();
            let images = cx
                .background_executor()
                .spawn(async move {
                    read.into_iter().filter_map(|(monitor, path)| Some((monitor, capture::load(&path)?))).collect::<Vec<_>>()
                })
                .await;
            let mut overlays = Vec::new();
            for (monitor, image) in &images {
                overlays.extend(overlay::open(monitor, image.clone(), transition, cx).await);
            }
            if !overlays.is_empty() {
                cx.background_executor().timer(COVER).await;
            }
            // Still the same playlist, and nobody touched anything meanwhile?
            let unchanged = |this: &Shell| this.transitions.manual == manual;
            let changed = this.update(cx, |shell, cx| {
                let go = unchanged(shell);
                if go {
                    change(shell);
                    cx.notify();
                }
                go
            });

            if changed.unwrap_or(false) && !overlays.is_empty() {
                // The backend removed the old files, so a readable one is the new wallpaper.
                let since = Instant::now();
                loop {
                    cx.background_executor().timer(POLL).await;
                    let paths = stills.clone();
                    let ready = cx
                        .background_executor()
                        .spawn(async move { paths.iter().all(|(_, path)| image::open(path).is_ok()) })
                        .await;
                    let interrupted = this.update(cx, |shell, _| !unchanged(shell)).unwrap_or(true);
                    // The old renderer stays up for `HANDOVER`, possibly above the new one:
                    // uncovering before it is gone would show the old wallpaper again.
                    let settled = since.elapsed() > HANDOVER + POLL * 2;
                    if (ready && settled) || interrupted || since.elapsed() > NEW_FRAME_TIMEOUT {
                        break;
                    }
                }
                if !duration.is_zero() && this.update(cx, |shell, _| unchanged(shell)).unwrap_or(false) {
                    for window in &overlays {
                        let _ = window.update(cx, |overlay, _, cx| overlay.start(duration, cx));
                    }
                    let since = Instant::now();
                    while since.elapsed() < duration && this.update(cx, |shell, _| unchanged(shell)).unwrap_or(false) {
                        cx.background_executor().timer(POLL.min(duration)).await;
                    }
                }
            }

            for window in overlays {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
            // A still is as large as the screen: free its texture.
            cx.update(|cx| {
                for (_, image) in images {
                    cx.drop_image(image, None);
                }
            });
            let _ = this.update(cx, |shell, _| shell.transitions.busy = false);
        })
        .detach();
    }
}
