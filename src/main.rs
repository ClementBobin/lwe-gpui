//! GPUI prototype of Wallpaper Engine for Linux.
//!
//! Layout of the code:
//! - `app`      the `Shell` state and the root view
//! - `views/`   one file per screen or panel
//! - `ui/`      small reusable pieces (button, artwork, text rows)
//! - `library`  reads the Steam Workshop folder
//! - `backend`  starts and stops `linux-wallpaperengine`
//! - `system/`  talks to the desktop (monitors)
//! - `config`   reads and writes the JSON files in ~/.config/lwe-gpui
//! - `types/`   data structs and enums
//! - `theme`    colors and sizes

mod app;
mod backend;
mod config;
mod library;
mod system;
mod theme;
mod types;
mod ui;
mod views;

use std::time::Duration;

use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

use crate::app::Shell;

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| {
            cx.new(|cx| {
                // Do not leave the renderer running after the window closes.
                cx.on_app_quit(|this: &mut Shell, _| {
                    this.stop();
                    async {}
                })
                .detach();

                // Once a second, let the running playlist move on when its time is up.
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        if this.update(cx, |shell, cx| shell.tick(cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();

                Shell::new(cx)
            })
        })
        .expect("failed to open the window");
        cx.activate(true);
    });
}
