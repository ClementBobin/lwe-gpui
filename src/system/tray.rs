//! The system tray icon (StatusNotifierItem) and its right-click menu.
//!
//! The menu runs on its own thread and sends `Command`s to the app through a channel.

use async_channel::Sender;
use ksni::{
    Icon,
    MenuItem,
    blocking::{Handle, TrayMethods},
    menu::{CheckmarkItem, StandardItem, SubMenu},
};

use crate::assets::APP_ICON;
use crate::types::Command;

/// What the menu needs to know. The app pushes a new copy when it changes.
#[derive(Clone, Default, PartialEq)]
pub struct TrayState {
    pub playlists: Vec<String>,
    /// Index of the rotating playlist.
    pub running: Option<usize>,
    pub now_playing: Option<String>,
    /// Whether Next and Previous make sense (a playlist is rotating).
    pub can_step: bool,
    pub muted: bool,
    pub paused: bool,
    /// Recently applied wallpapers as `(key, title)`, newest first.
    pub recent: Vec<(String, String)>,
}

struct LweTray {
    state: TrayState,
    commands: Sender<Command>,
}

impl LweTray {
    fn send(&self, command: Command) {
        let _ = self.commands.send_blocking(command);
    }
}

fn command_item(label: impl Into<String>, enabled: bool, command: Command) -> MenuItem<LweTray> {
    StandardItem {
        label: label.into(),
        enabled,
        activate: Box::new(move |tray: &mut LweTray| tray.send(command.clone())),
        ..Default::default()
    }
    .into()
}

fn note(label: impl Into<String>) -> MenuItem<LweTray> {
    StandardItem { label: label.into(), enabled: false, ..Default::default() }.into()
}

impl ksni::Tray for LweTray {
    fn id(&self) -> String {
        "lwe-gpui".into()
    }

    fn title(&self) -> String {
        "Wallpaper Engine".into()
    }

    /// The app's icon as pixels. There is no `icon_name`: a host would prefer a theme icon by
    /// that name, which may be an older copy.
    fn icon_pixmap(&self) -> Vec<Icon> {
        [22, 32, 48, 64].into_iter().filter_map(app_icon).collect()
    }

    /// Left click opens the window.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::ShowWindow);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let state = &self.state;
        let mut items: Vec<MenuItem<Self>> = Vec::new();

        if let Some(title) = &state.now_playing {
            items.push(note(format!("Now playing: {title}")));
            items.push(MenuItem::Separator);
        }
        items.push(command_item("Open Wallpaper Engine", true, Command::ShowWindow));

        // The second menu, opened to the side when the pointer is over "Playlists".
        let playlists: Vec<MenuItem<Self>> = if state.playlists.is_empty() {
            vec![note("No playlists yet")]
        } else {
            state
                .playlists
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    let label = if state.running == Some(i) { format!("▶ {name}") } else { name.clone() };
                    command_item(label, true, Command::PlayPlaylist(i))
                })
                .collect()
        };
        items.push(SubMenu { label: "Playlists".into(), submenu: playlists, ..Default::default() }.into());

        let recent: Vec<MenuItem<Self>> = if state.recent.is_empty() {
            vec![note("Nothing applied yet")]
        } else {
            state
                .recent
                .iter()
                // A single underscore would be read as the menu's shortcut marker.
                .map(|(key, title)| command_item(title.replace('_', "__"), true, Command::PlayRecent(key.clone())))
                .collect()
        };
        items.push(SubMenu { label: "Recent wallpapers".into(), submenu: recent, ..Default::default() }.into());
        items.push(command_item("Random wallpaper", true, Command::Random));

        items.push(MenuItem::Separator);
        items.push(command_item("Previous wallpaper", state.can_step, Command::Previous));
        items.push(command_item("Next wallpaper", state.can_step, Command::Next));
        items.push(command_item("Stop", state.now_playing.is_some(), Command::Stop));
        items.push(
            CheckmarkItem {
                label: "Pause".into(),
                enabled: state.now_playing.is_some(),
                checked: state.paused,
                activate: Box::new(|tray: &mut LweTray| tray.send(Command::TogglePause)),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            CheckmarkItem {
                label: "Mute".into(),
                checked: state.muted,
                activate: Box::new(|tray: &mut LweTray| tray.send(Command::ToggleMute)),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(command_item("Quit", true, Command::Quit));
        items
    }
}

/// The app's icon drawn `size` pixels square, in the ARGB byte order the tray protocol takes.
fn app_icon(size: u32) -> Option<Icon> {
    let tree = resvg::usvg::Tree::from_str(APP_ICON, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let data = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.alpha(), color.red(), color.green(), color.blue()]
        })
        .collect();
    Some(Icon { width: size as i32, height: size as i32, data })
}

/// The running tray icon.
pub struct Tray {
    handle: Handle<LweTray>,
    last: TrayState,
}

impl Tray {
    /// Starts the tray. Returns `None` when the desktop has no StatusNotifier host
    /// (for example GNOME without an extension).
    pub fn start(commands: Sender<Command>) -> Option<Self> {
        let tray = LweTray { state: TrayState::default(), commands };
        let handle = tray.spawn().ok()?;
        Some(Self { handle, last: TrayState::default() })
    }

    /// Updates the menu when something changed.
    pub fn sync(&mut self, state: TrayState) {
        if state == self.last {
            return;
        }
        self.last = state.clone();
        self.handle.update(move |tray| tray.state = state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_icon_can_be_drawn_for_the_tray() {
        let icon = app_icon(32).expect("assets/lwe-gpui.svg is a readable SVG");
        assert_eq!(icon.data.len(), 32 * 32 * 4);
        assert!(icon.data.chunks(4).any(|argb| argb[0] == 255));
    }
}
