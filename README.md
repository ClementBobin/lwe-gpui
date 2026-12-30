# lwe-gpui

GPUI prototype of the Installed screen of Wallpaper Engine for Linux.

```sh
devenv shell        # Rust toolchain and system libraries
dev                 # cargo run
```

With direnv, `direnv allow` enters the shell automatically.

## Application menu

The app adds itself to your application menu as **Linux Wallpaper Engine** the first time it runs
(`~/.local/share/applications` and `~/.local/share/icons`), and keeps the entry pointing at the
program you last started. It leaves an entry you wrote yourself alone. With Nix, the package
installs the entry instead.

## The app icon

`assets/lwe-gpui.svg` is the only copy. The sidebar logo, the tray icon and the application menu
entry all come from it: change the file and build again. Keep it square, with any text turned
into paths. Your desktop may keep showing the old menu icon until you log in again.

## One app at a time

Starting the app while it is already running, also when it sits in the tray, closes the previous one
first. Its wallpapers stop, and the new app starts them again as "On startup, play" says in Settings.

## Nix / NixOS (flakes)

x86_64 Linux only, with flakes enabled. Nix compiles the app from source the first time.
`linux-wallpaperengine` comes with it; one already on your PATH is used instead. On a distro
other than NixOS, run it through nixGL if the GPU driver is not found.

Run it without installing:

```sh
nix run github:ClementBobin/lwe-gpui
```

Leave "Launch on startup" off for such a run: Nix garbage collection removes the build it points to.

To install it, add the flake as an input:

```nix
# flake.nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    lwe-gpui.url = "github:ClementBobin/lwe-gpui";
  };

  # Pass `inputs` to your modules: `specialArgs = { inherit inputs; };` in nixosSystem,
  # `extraSpecialArgs = { inherit inputs; };` in Home Manager.
  outputs = inputs: { /* your system outputs */ };
}
```

Then add the package, in a NixOS module:

```nix
{ inputs, pkgs, ... }:
{
  environment.systemPackages = [
    inputs.lwe-gpui.packages.${pkgs.stdenv.hostPlatform.system}.default
  ];
}
```

or in a Home Manager module:

```nix
{ inputs, pkgs, ... }:
{
  home.packages = [
    inputs.lwe-gpui.packages.${pkgs.stdenv.hostPlatform.system}.default
  ];
}
```

Installed this way, the app is listed in your application menu as **Linux Wallpaper Engine**.
(`nix run` adds no menu entry.)

`nix flake update lwe-gpui` gets a newer version.

## Releases

A push to `main` runs the tests and then [semantic-release](https://semantic-release.org), which
picks the next version from the commit messages: `fix:` gives a patch release, `feat:` a minor one,
and a `BREAKING CHANGE:` footer a major one. It updates `Cargo.toml` and `CHANGELOG.md`, tags the
commit and publishes a GitHub release with a Linux archive. Other commit messages release nothing.

## Layout

```
devenv.nix, devenv.yaml, .envrc   dev shell
src/
  main.rs         window setup
  app.rs          Shell state, apply/stop, root view
  theme.rs        colors and sizes
  assets.rs       embedded SVG icons (draw with ui::icon("name", size, color))
  library.rs      reads the Steam Workshop folder (placeholders if none)
  backend.rs      starts/stops linux-wallpaperengine
  config.rs       JSON files in ~/.config/lwe-gpui (settings, playlists)
  transitions/    playlist transitions: effects (fade, slide, wipe), still capture, overlay window, engine
  types/          data types: Wallpaper, Page, KindFilter, Settings, Display, Playlist
  system/         monitors (Wayland xdg-output, X11 RandR, CLI fallback), wallpaper size/resolution, compatibility scan, the system tray, and the Steam Workshop (Steamworks SDK, steamcmd)
  ui/             reusable pieces: buttons, icons, artwork, search field, heading/fact
  views/          sidebar, installed (grid), details, displays, settings, playlists, playlist_editor, workshop, status_bar
```

To add a screen: create `src/views/<name>.rs` with an `impl Shell` method,
declare it in `views/mod.rs`, and call it from `app.rs`.

## Keyboard

| Key | Does |
|---|---|
| Tab / Shift+Tab | Next / previous control |
| Enter or Space | Press the focused control |
| Arrows, Home, End | Move in the wallpaper grids |
| Left / Right | Move a focused slider |
| PageUp / PageDown | Scroll the details panel, Workshop or Settings |
| Ctrl+1 … Ctrl+5 | Installed, Workshop, Playlists, Displays, Settings |
| Ctrl+F | Search the Installed page |
| Esc | Close the menu, window, panel or selection |

## Running a wallpaper

Apply starts `linux-wallpaperengine` (it must be on your PATH) on the monitor chosen
in Displays, with the options from Settings. If monitors cannot be detected, or the
wallpapers are placeholders, Apply is only simulated.

Monitors are detected the same way the renderer sees them: through `wl_output` + `xdg-output`
on Wayland and the RandR extension on X11 (no external tools needed), and only if both fail
through `wlr-randr` / `xrandr`. The name passed to `--screen-root` is the connector name
(`DP-2`, `HDMI-A-1`). Under a Wayland session the Wayland backend goes first, so XWayland
names such as `XWAYLAND0` are never offered.

Playlists rotate while the app is open (a timer ticks once a second); closing the app stops
them. The name field handles typing and backspace only (no cursor movement or IME yet).

Settings and playlists are saved in `~/.config/lwe-gpui/settings.json` and `playlists.json`. Check the renderer options
they produce against `linux-wallpaperengine --help`.

On a distro other than NixOS, the GPU driver may not be found from the Nix shell
(Vulkan errors at start-up). Run through nixGL.

## Playlist editor and transitions

A playlist has a rotation interval (at least 5 s), an order, a transition and its time, and these
options: let videos finish, change while paused, always start with the first wallpaper, and show
that first one at startup only. **Overrides** replace the global scaling, volume, audio-reactive,
mouse, parallax and particle settings while the playlist runs; a wallpaper's own override still wins.

The renderer cannot blend wallpapers, so the app draws transitions (`src/transitions/`): it covers
the monitor with a still of the old wallpaper, restarts the renderer underneath, then animates the
still away. The still is the frame the renderer saves shortly after it starts (`--screenshot`), so a
moving scene can jump slightly when a transition begins. A change takes about 2 s longer than the
transition time, while the new renderer takes over.

Transitions need a Wayland compositor with layer shell (not KDE Plasma or GNOME, not X11) and a
`linux-wallpaperengine` with `--layer`. Elsewhere the wallpaper just switches. Stretched and window
mode playlists do not animate.

Available: none, none (less flicker), random, fade, fade to black, horizontal and vertical slide,
horizontal and vertical fade. To add one, add a `Transition` variant and describe its frames.

## Stretching across monitors

The arrow next to an **Apply** button has **Stretch across all**, which runs one `linux-wallpaperengine --screen-span A,B,...`
process, so a single wallpaper covers several monitors. On the Displays page you can save a **display
group** (two or more monitors); every group then has its own "Stretch: ..." line under that arrow.
Applying something else to one monitor of a stretched wallpaper ends the stretch for it, and Stop on
one of them stops all of them. The span uses the scaling of its first monitor. The renderer needs
`xdg-output` for this, so it works on Wayland only. Playlists are not stretched.

## Workshop

- **Browsing** uses the Steamworks SDK: Steam must be running, with an account that owns Wallpaper
  Engine. No API key is needed. Steam shows Wallpaper Engine as running while you browse, until the
  helper closes (45 seconds after the last request), or as soon as all downloads and unsubscribes are done. Pages hold 50 items.
  Preview images and avatars are cached in `~/.cache/lwe-gpui`.
- **Details** show the star rating, the download size and the creator (click to open the profile in Steam).
- **Installed details** are offline. **Load Steam info** adds the rating, creator, subscribers and
  description from Steam.
- **Subscribe / Unsubscribe** use the Steamworks SDK. Steam must be running, with an account that owns
  Wallpaper Engine. **Subscribe** (Workshop details) downloads the wallpaper and adds it to Installed.
  **Unsubscribe** (details panel) asks for a second click.
- **Mass unsubscribe**: on Installed press **Select**, tick wallpapers (or **Select all shown**), then
  press **Unsubscribe N** twice.
- The SDK runs in a short-lived helper (`lwe-gpui --steam-helper`), so Steam shows Wallpaper Engine as
  running only while a request or download is in progress.
- `cargo run` finds `libsteam_api.so` by itself. If you copy or install the binary, put that file next to
  it (it is in `target/<profile>/build/steamworks-sys-*/out/`).
- Flatpak Steam is not expected to work with the SDK.
- **Optional**: set `"steam_user"` in `settings.json` to get a "Download with steamcmd" button. The account
  must own Wallpaper Engine and have logged in with `steamcmd +login <user>` once (no password prompt here).
  Files go to `~/.local/share/lwe-gpui/workshop`, which Installed also reads.

## Wallpaper properties

The details panel has a **Properties** block with what the wallpaper's author made adjustable: switches,
sliders and drop-down lists. They are read from `general.properties` in the wallpaper's `project.json`,
and a changed one is saved with the other per-wallpaper overrides in `overrides.json` and passed to
the renderer as `--set-property name=value` (`1`/`0` for switches). A value equal to the author's
default is not stored. Colors (presets, RGB sliders or hex), text, file and folder
properties can be edited too, and properties hidden by the author's conditions are not shown.

## Audio

Volume, mute and audio-reactive effects are set globally in Settings (and with the slider and
speaker in the status bar), and can be overridden per wallpaper in the details panel. Overrides
are saved in `~/.config/lwe-gpui/overrides.json`. Audio changes restart the affected renderers
right away.

Each monitor runs its own `linux-wallpaperengine` process. When several monitors show the same
wallpaper, only one of them (the primary monitor first) plays sound, the others get `--silent`.

## Compatibility

Each wallpaper has a status like in jagrat7/linux-wallpaper-engine: Perfect, Minor Issues,
Major Issues, Broken or Unknown, shown as a dot on its card and as a selector in the details
panel. It is judged from what `linux-wallpaperengine` prints on stderr (warnings such as
"not supported" or "missing texture" mean Minor, crashes or an early exit mean Broken), both
while a wallpaper plays and in Settings > Compatibility > Rescan, which starts every untested
wallpaper hidden for 5 seconds, three at a time. Picking a status by hand is final: tests never
replace it, and an automatic result only replaces an older one when it is worse. Results are
saved in `~/.config/lwe-gpui/compatibility.json`.

## Debug logs

The terminal icon in the status bar opens the renderer's command line and live output
(stdout in white, stderr in amber), with Copy buttons. The last 3000 lines are kept.

## Tray

Closing the window keeps the app (and the wallpaper) running in the system tray.
Right-click the tray icon:

- **Open Wallpaper Engine** (left click does the same)
- **Playlists**: hover to open a second menu and pick the playlist to start
- **Recent wallpapers**: the last eight applied, **Random wallpaper** (both use the selected monitor)
- **Previous / Next wallpaper** (while a playlist rotates), **Pause** (freezes the renderers until you resume or apply something), **Stop**, **Mute**
- **Quit**: exits the app and stops the wallpaper

Turn this off with "Keep running in the tray" in Settings. `lwe-gpui --background` starts
in the tray without a window. The tray needs a StatusNotifier host: KDE, XFCE and most
panels have one; GNOME needs the AppIndicator extension. Without one, closing the window quits.

### Wallpapers you play are checked too

While a wallpaper plays, the app reads what the renderer prints. Errors set or worsen its compatibility result at once. A wallpaper that has run for 30 seconds without printing any error, and has no result yet, is marked **Perfect** (not while paused). A result you set by hand is never changed, and results only get worse this way: use **Rescan all** to test again.

## Apply and startup

The **Apply** button of a wallpaper or playlist applies to the current monitor (the one picked on the Displays page). The arrow next to it lists the other places: one chosen monitor, clone to all displays, stretch across all, or stretch across a saved group. The power button makes the app start with that wallpaper or playlist.

## Layouts and animations

Settings, Appearance:

- **Layout**: Sidebar, Icon rail (details slide in as a drawer) or Top tabs (floating playback dock).
- **Animations**: System, Full, Reduced (short fades only) or Off. System follows the GNOME/GTK
  `enable-animations` setting and KDE's animation speed, read when the app starts.

**Uninstall** unsubscribes a subscribed Workshop item (Steam must be running) and deletes its files.

## Theme files

Put JSON files in `~/.config/lwe-gpui/themes/` and pick one under Settings, Appearance, Theme file
("Add Nord example" writes one to start from, also in `src/themes/nord.json`). Every part is optional:

- `colors` (dark theme) and `light` (light theme): `background`, `card`, `raised`, `line`, `text`,
  `muted`, `accent`, `accent_hover`, `accent_text`, `accent_soft`, `green`, `amber`, `red`,
  `red_border`, `red_bg`, `red_bg_hover`, `red_text`, `glow`, as `"#rrggbb"`.
- `sizes`: `sidebar_width` (170 to 300), `rail_width` (56 to 96), `details_width` (320 to 480).
- `animation`: `duration_ms` (up to 600), `card_rise_px` (up to 32), `hover_lift_px` (up to 4), `equalizer`.

A theme does not change the layout, and "Animations" still decides whether anything moves.
Press Reload after editing a file.
