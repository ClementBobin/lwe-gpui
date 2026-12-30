//! GPUI prototype of Wallpaper Engine for Linux.
//!
//! Layout of the code:
//! - `app`      the `Shell` state and the root view
//! - `views/`   one file per screen or panel
//! - `ui/`      small reusable pieces (button, artwork, text rows)
//! - `library`  reads the Steam Workshop folder
//! - `backend`  starts and stops `linux-wallpaperengine`
//! - `transitions/` playlist transitions (effects and the overlay that draws them)
//! - `system/`  talks to the desktop (monitors, tray, Steam Workshop)
//! - `config`   reads and writes the JSON files in ~/.config/lwe-gpui
//! - `types/`   data structs and enums
//! - `theme`    colors and sizes

mod app;
mod assets;
mod backend;
mod config;
mod library;
mod system;
mod theme;
mod transitions;
mod types;
mod ui;
mod views;

use std::time::Duration;

use gpui::{
    App, Bounds, Entity, QuitMode, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};

use crate::{app::Shell, assets::Assets, system::tray::Tray, types::{Command, Settings}};

/// Opens the window on the existing `Shell`, so closing and reopening keeps all state.
fn open_main_window(shell: Entity<Shell>, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Linux Wallpaper Engine".into()), ..Default::default() }),
        // The name of the desktop entry, so the compositor shows the window under its icon.
        app_id: Some("lwe-gpui".into()),
        ..Default::default()
    };
    cx.open_window(options, move |_, _| shell).detach_and_log_err(cx);
    cx.activate(true);
}

fn show_window(shell: &Entity<Shell>, cx: &mut App) {
    match cx.windows().into_iter().find_map(|window| window.downcast::<Shell>()) {
        Some(window) => {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
        None => open_main_window(shell.clone(), cx),
    }
}

/// Keeps the MangoHud overlay off this app and the renderers it starts, which inherit this.
fn disable_mangohud() {
    let preload = std::env::var("LD_PRELOAD").ok().map(|list| {
        list.split([':', ' ']).filter(|lib| !lib.is_empty() && !lib.contains("MangoHud")).collect::<Vec<_>>().join(":")
    });
    // SAFETY: called first thing in `main`, before any other thread exists.
    unsafe {
        std::env::set_var("MANGOHUD", "0");
        std::env::set_var("DISABLE_MANGOHUD", "1");
        if let Some(preload) = preload {
            std::env::set_var("LD_PRELOAD", preload);
        }
    }
}

fn main() {
    disable_mangohud();
    // Started by ourselves to talk to Steam: no window, no tray.
    if system::steam::run_helper_if_asked() {
        return;
    }
    let (commands, receiver) = async_channel::unbounded::<Command>();
    // Only one app at a time: the previous one quits before this one touches anything.
    match system::instance::take_over(&system::instance::folder()) {
        Ok(listener) => {
            let commands = commands.clone();
            system::instance::listen(listener, move |newer| {
                let _ = commands.send_blocking(Command::Quit);
                // Closed by the system when this process ends.
                std::mem::forget(newer);
            });
        }
        Err(error) => eprintln!("lwe-gpui: cannot check for a running app: {error}"),
    }
    if let Err(error) = system::desktop_entry::install() {
        eprintln!("lwe-gpui: cannot write the application menu entry: {error}");
    }
    // Started before the window, so we know whether closing the window may keep the app alive.
    let tray = Settings::load().tray_enabled.then(|| Tray::start(commands)).flatten();
    let in_tray = tray.is_some();
    // `--background` starts in the tray without a window (for autostart).
    let start_hidden = in_tray && std::env::args().any(|arg| arg == "--background");
    let quit_mode = if in_tray { QuitMode::Explicit } else { QuitMode::Default };

    gpui_platform::application().with_assets(Assets).with_quit_mode(quit_mode).run(move |cx: &mut App| {
        let shell = cx.new(|cx| {
            // Do not leave the renderer running after the app quits.
            cx.on_app_quit(|this: &mut Shell, _| {
                this.stop();
                async {}
            })
            .detach();

            // Once a second: update the tray and let the running playlist move on.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |shell, cx| shell.tick(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();

            let mut shell = Shell::new(cx, tray);
            shell.run_startup();
            shell
        });

        // Closing the last window quits, unless the tray keeps the app running.
        let observed = shell.clone();
        cx.on_window_closed(move |cx, closed| {
            let shell = observed.read(cx);
            let keep_running = in_tray && shell.settings.run_in_background;
            // Transition overlays are windows too; only closing the main window counts.
            let main_closed = shell.focus_window == Some(closed);
            let main_open = cx.windows().into_iter().any(|window| window.downcast::<Shell>().is_some());
            if (main_closed || cx.windows().is_empty() && shell.focus_window.is_some()) && !main_open && !keep_running {
                cx.quit();
            }
        })
        .detach();

        // Commands from the tray menu, and the request to quit from a newer app.
        let handler = shell.clone();
        cx.spawn(async move |cx| {
            while let Ok(command) = receiver.recv().await {
                cx.update(|cx| match command {
                    Command::Quit => cx.quit(),
                    Command::ShowWindow => show_window(&handler, cx),
                    other => handler.update(cx, |shell, cx| shell.run_command(other, cx)),
                });
            }
        })
        .detach();

        if !start_hidden {
            open_main_window(shell, cx);
        }
    });
}
