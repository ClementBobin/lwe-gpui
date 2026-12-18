# lwe-gpui

GPUI prototype of the Installed screen of Wallpaper Engine for Linux.

```sh
devenv shell        # Rust toolchain and system libraries
dev                 # cargo run
```

With direnv, `direnv allow` enters the shell automatically.

## Layout

```
devenv.nix, devenv.yaml, .envrc   dev shell
src/
  main.rs         window setup
  app.rs          Shell state, apply/stop, root view
  theme.rs        colors and sizes
  library.rs      reads the Steam Workshop folder (placeholders if none)
  backend.rs      starts/stops linux-wallpaperengine
  config.rs       JSON files in ~/.config/lwe-gpui (settings, playlists)
  types/          data types: Wallpaper, Page, KindFilter, Settings, Display, Playlist
  system/         monitors, the system tray, and the Steam Workshop (HTTP, steamcmd)
  ui/             reusable pieces: button, artwork, heading/fact
  views/          sidebar, installed (grid), details, displays, settings, playlists, playlist_editor, workshop, status_bar
```

To add a screen: create `src/views/<name>.rs` with an `impl Shell` method,
declare it in `views/mod.rs`, and call it from `app.rs`.

## Running a wallpaper

Apply starts `linux-wallpaperengine` (it must be on your PATH) on the monitor chosen
in Displays, with the options from Settings. If monitors cannot be detected, or the
wallpapers are placeholders, Apply is only simulated.

Playlists rotate while the app is open (a timer ticks once a second); closing the app stops
them. The name field handles typing and backspace only (no cursor movement or IME yet).

Settings and playlists are saved in `~/.config/lwe-gpui/settings.json` and `playlists.json`. Check the renderer options
they produce against `linux-wallpaperengine --help`.

On a distro other than NixOS, the GPU driver may not be found from the Nix shell
(Vulkan errors at start-up). Run through nixGL.

## Workshop

- **Browsing** uses Steam's Web API. Get a free key at <https://steamcommunity.com/dev/apikey>
  and put it in `~/.config/lwe-gpui/settings.json` as `"steam_api_key"` (or export `STEAM_API_KEY`).
  Preview images are cached in `~/.cache/lwe-gpui/previews`.
- **Getting a wallpaper**: "Open in Steam" opens its page in the Steam client. Subscribe there,
  and when Steam has downloaded it press Refresh in Installed.
- **Optional**: set `"steam_user"` in `settings.json` to get a "Download with steamcmd" button. The account
  must own Wallpaper Engine and have logged in with `steamcmd +login <user>` once (no password prompt here).
  Files go to `~/.local/share/lwe-gpui/workshop`, which Installed also reads.

## Tray

Closing the window keeps the app (and the wallpaper) running in the system tray.
Right-click the tray icon:

- **Open Wallpaper Engine** (left click does the same)
- **Playlists**: hover to open a second menu and pick the playlist to start
- **Previous / Next wallpaper** (while a playlist rotates), **Stop**
- **Quit**: exits the app and stops the wallpaper

Turn this off with "Keep running in the tray" in Settings. `lwe-gpui --background` starts
in the tray without a window. The tray needs a StatusNotifier host: KDE, XFCE and most
panels have one; GNOME needs the AppIndicator extension. Without one, closing the window quits.
