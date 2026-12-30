use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, FontWeight, KeyDownEvent, Stateful, Window, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{Popup, SettingMenu, Shell},
    theme,
    types::{Compat, GridSize, LayoutMode, MAX_SCAN_WORKERS, MotionMode, Page, Scaling, Settings, ThemeMode, parse_size, startup::StartupMode},
    ui::{
        button, checkbox, edit_text, ghost_button, icon, icon_button, page_title, popup_item, primary_button, row, row_with, text_field,
    },
};

const FPS_CHOICES: [u32; 4] = [30, 60, 90, 144];

/// Width of the list of sections on the left.
const NAV_W: f32 = 210.;
/// The widest the page gets; beyond it, it sits in the middle of the window.
const PAGE_W: f32 = 1500.;
/// Below this much room, the sections move above the card.
const COMPACT_BELOW: f32 = 760.;
/// A card at least this wide lays its settings out in two columns.
const TWO_COLUMNS_FROM: f32 = 900.;
/// Space on each side of the line between the two columns.
const COLUMN_PAD: f32 = 20.;
/// Rows that keep the whole width of the card, by the words the search finds them with.
const WIDE_ROWS: [&str; 6] = ["theme file", "layout sidebar", "animations motion", "assets folder", "scan all", "system tray"];

/// The sections of the page, in the order of the list.
const SECTIONS: [&str; 6] = [
    "Startup and window",
    "Playback and display",
    "Appearance",
    "Library",
    "Compatibility",
    "Shortcuts",
];

/// The icon of each section in the list.
const SECTION_ICONS: [&str; 6] = ["play", "volume-2", "star", "folder", "check", "terminal"];

/// A row of a section, with the words (in lower case) the settings search finds it by.
type Row = (&'static str, Div);

impl Shell {
    fn toggle(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Div {
        self.toggle_with(label, on, field, false, None, cx)
    }

    /// A toggle that restarts the running renderers right away (audio settings).
    fn live_toggle(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Div {
        self.toggle_with(label, on, field, true, None, cx)
    }

    /// A toggle that also runs `then` after the value changed.
    fn toggle_then(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        then: fn(&mut Shell),
        cx: &mut Context<Self>,
    ) -> Div {
        self.toggle_with(label, on, field, false, Some(then), cx)
    }

    fn toggle_with(
        &self,
        label: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        live: bool,
        then: Option<fn(&mut Shell)>,
        cx: &mut Context<Self>,
    ) -> Div {
        row(label, self.switch_for(label, on, field, live, then, cx))
    }

    fn switch_for(
        &self,
        id: &'static str,
        on: bool,
        field: fn(&mut Settings) -> &mut bool,
        live: bool,
        then: Option<fn(&mut Shell)>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        checkbox(id, on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let value = field(&mut this.settings);
            *value = !*value;
            if let Some(then) = then {
                then(this);
            }
            if live {
                this.commit_playback();
            } else {
                this.save_settings();
            }
            cx.notify();
        }))
    }

    /// A row that is shown dimmed and does nothing, because what it depends on is off.
    fn disabled(row: Div, off: bool) -> Div {
        if off { row.opacity(0.4) } else { row }
    }

    /// A bordered button that opens a list of choices below it, like "60 FPS  v".
    /// `pick` stores choice `i` in the settings.
    fn setting_select(
        &self,
        id: &'static str,
        menu: SettingMenu,
        label: String,
        choices: Vec<String>,
        current: usize,
        pick: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.popup == Some(Popup::Setting(menu));
        let button = div()
            .id(id)
            .keyboard()
            .flex()
            .items_center()
            .gap_2()
            .h(px(38.))
            .px_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if open { theme::accent() } else { theme::line() }))
            .bg(rgb(theme::raised()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(label)
            .child(icon("chevron-down", 13., theme::muted()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let this_menu = Popup::Setting(menu);
                this.popup = if this.popup == Some(this_menu) { None } else { Some(this_menu) };
                cx.notify();
            }));

        let list = open.then(|| {
            let items: Vec<Stateful<Div>> = choices
                .into_iter()
                .enumerate()
                .map(|(i, choice)| {
                    popup_item((id, i), i == current, div().child(choice)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            pick(&mut this.settings, i);
                            this.save_settings();
                            this.popup = None;
                            cx.notify();
                        },
                    ))
                })
                .collect();
            deferred(
                div()
                    .id((id, 99usize))
                    .track_focus(&self.popup_focus)
                    .tab_group()
                    .absolute()
                    .top_10()
                    .right_0()
                    .min_w(px(150.))
                    .whitespace_nowrap()
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded_lg()
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .children(items),
            )
            .with_priority(2)
        });
        div().relative().child(button).children(list)
    }

    /// A titled group at the bottom of a card: a row of exclusive choices and what the picked one does.
    fn segmented(
        &self,
        id: &'static str,
        icon_name: &'static str,
        title: &'static str,
        labels: Vec<&'static str>,
        current: usize,
        note: &'static str,
        pick: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> Div {
        let choices = labels.into_iter().enumerate().map(|(i, label)| {
            button((id, i), label, i == current).h(px(40.)).px_4().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                pick(&mut this.settings, i);
                this.save_settings();
                cx.notify();
            }))
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt(px(10.))
            .border_t_1()
            .border_color(rgb(theme::line()))
            .child(Self::group_title(icon_name, title))
            .child(div().flex().flex_wrap().gap(px(6.)).children(choices))
            .child(div().text_xs().text_color(rgb(theme::muted())).child(note))
    }

    pub(crate) fn group_title(icon_name: &'static str, title: &'static str) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .font_weight(FontWeight::BOLD)
            .child(icon(icon_name, 16., theme::fg()))
            .child(title)
    }

    fn volume_control(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(self.volume_slider("settings-volume", self.settings.volume, 160., |this, value| this.settings.volume = value, cx))
            .child(div().w(px(44.)).text_right().text_color(rgb(theme::muted())).child(format!("{}%", self.settings.volume)))
    }

    /// The summary line of the compatibility card: counts by result, or the scan's progress.
    fn compat_summary(&self) -> Div {
        let statuses: Vec<Compat> = self
            .library
            .iter()
            .filter_map(|w| self.compat.get(&w.key()))
            .map(|record| record.status)
            .filter(|&status| status != Compat::Unknown)
            .collect();
        let count = |wanted: Compat| statuses.iter().filter(|&&status| status == wanted).count();
        let chip = |icon_name: &'static str, status: Compat| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_color(rgb(status.color()))
                .child(icon(icon_name, 13., status.color()))
                .child(count(status).to_string())
        };
        let text = if let Some(scan) = &self.scan {
            let (done, total, current) = scan.progress();
            div().text_color(rgb(theme::muted())).child(format!("Testing {done}/{total}  {current}"))
        } else if !self.scan_note.is_empty() {
            div().text_color(rgb(theme::muted())).child(self.scan_note.clone())
        } else {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(chip("circle-check", Compat::Perfect))
                .child(chip("triangle-alert", Compat::Minor))
                .child(chip("triangle-alert", Compat::Major))
                .child(chip("circle-x", Compat::Broken))
                .child(div().text_color(rgb(theme::muted())).child(format!("{} tested", statuses.len())))
        };
        div().px_3().py(px(10.)).rounded_lg().bg(rgb(theme::raised())).child(text)
    }

    /// "Assets folder": where Wallpaper Engine's `assets` are, when the renderer cannot find them.
    fn assets_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let field = text_field("assets-dir", &self.assets_focus, &self.assets_draft, "Automatic (or drop a folder here)", 220., window)
            .flex_1()
            .min_w(px(160.))
            .h(px(38.))
            .flex()
            .items_center()
            .bg(rgb(theme::raised()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    this.commit_assets();
                } else {
                    edit_text(&mut this.assets_draft, event, 200);
                }
                cx.notify();
            }));
        let save = ghost_button("assets-dir-save", "save", "Save").h(px(38.)).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.commit_assets();
                cx.notify();
            },
        ));
        let note = if self.settings.assets_dir.trim().is_empty() {
            "Leave empty: the renderer finds the assets of the Steam install by itself. Only fill this in when it reports \
             \"Cannot find a valid assets folder\". You can drop the folder here from your file manager."
                .to_string()
        } else {
            format!("Passed to the renderer as --assets-dir {}", self.settings.assets_arg().unwrap_or_default())
        };
        // A folder dragged from the file manager (Dolphin...) fills the setting in and saves it.
        div()
            .flex()
            .flex_col()
            .gap_1()
            .rounded_lg()
            .border_1()
            .border_color(gpui::hsla(0., 0., 0., 0.))
            .drag_over::<gpui::ExternalPaths>(|style, _, _, _| style.border_color(rgb(theme::accent())).bg(rgb(theme::accent_soft())))
            .on_drop(cx.listener(|this, dropped: &gpui::ExternalPaths, _, cx| {
                match Settings::assets_from_drop(dropped.paths()) {
                    Some(folder) => {
                        this.assets_draft = folder.to_string_lossy().into_owned();
                        this.commit_assets();
                    }
                    None => this.status = "Drop a folder here".into(),
                }
                cx.notify();
            }))
            .child("Assets folder")
            .child(div().flex().items_center().gap_2().child(field).child(save))
            .child(div().text_xs().text_color(rgb(theme::muted())).child(note))
    }

    /// Saves the typed assets folder when it is empty or an existing folder.
    fn commit_assets(&mut self) {
        let draft = self.assets_draft.trim().to_string();
        let mut candidate = self.settings.clone();
        candidate.assets_dir = draft.clone();
        let exists = candidate.assets_arg().is_none_or(|dir| std::path::Path::new(&dir).is_dir());
        if exists {
            self.assets_draft = draft;
            self.settings = candidate;
            self.save_settings();
            self.sync_renderers();
        } else {
            self.status = "That folder does not exist".into();
        }
    }

    /// Saves the typed window size when it is empty or looks like 1920x1080.
    fn commit_window_size(&mut self) {
        let draft = self.window_size_draft.trim().to_lowercase();
        if draft.is_empty() || parse_size(&draft).is_some() {
            self.window_size_draft = draft.clone();
            self.settings.window_size = draft;
            self.save_settings();
            self.sync_renderers();
        } else {
            self.status = "The window size must look like 1920x1080".into();
        }
    }

    fn startup_rows(&self, cx: &mut Context<Self>) -> Vec<Row> {
        let s = &self.settings;
        let tray_works = s.tray_enabled && self.tray.is_some();
        // The tray is created when the app starts, so a change of the switch waits for a restart.
        let restart_needed = s.tray_enabled != self.tray.is_some();

        let startup_select = self.setting_select(
            "startup-select",
            SettingMenu::Startup,
            s.startup_mode.label().to_string(),
            StartupMode::ALL.iter().map(|mode| mode.label().to_string()).collect(),
            StartupMode::ALL.iter().position(|&mode| mode == s.startup_mode).unwrap_or(usize::MAX),
            |s, i| s.startup_mode = StartupMode::ALL[i],
            cx,
        );
        let startup_note = match s.startup_mode {
            StartupMode::Nothing => "The desktop is left as it is.".to_string(),
            StartupMode::Last => "Starts with what you applied last, on the same monitors.".to_string(),
            StartupMode::Random => "Starts with a random installed wallpaper on every monitor.".to_string(),
            StartupMode::Chosen => match self.startup_choice_name() {
                Some(name) => format!("Starts with {name} on every monitor. Change it from Displays → Apply to displays."),
                None => "Nothing chosen yet: open Displays, pick an item in \"Apply to displays\" and press \"Start with this at launch\".".to_string(),
            },
        };
        let tray_label = div().flex().flex_col().child("Enable system tray").children(restart_needed.then(|| {
            div().text_xs().text_color(rgb(theme::muted())).child("Takes effect the next time the app starts")
        }));
        let mut rows = vec![
            (
                "on startup, play wallpaper playlist launch",
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(row("On startup, play", startup_select))
                    .child(div().text_xs().text_color(rgb(theme::muted())).child(startup_note)),
            ),
            (
                "launch on startup autostart login",
                self.toggle_then("Launch on startup", s.launch_on_startup, |s| &mut s.launch_on_startup, |this| this.sync_autostart(), cx),
            ),
            (
                "enable system tray icon",
                row_with(tray_label, self.switch_for("Enable system tray", s.tray_enabled, |s| &mut s.tray_enabled, false, None, cx)),
            ),
            (
                "minimize on startup tray",
                Self::disabled(
                    self.toggle_then("Minimize on startup", s.minimize_on_startup, |s| &mut s.minimize_on_startup, |this| this.sync_autostart(), cx),
                    !s.tray_enabled,
                ),
            ),
            (
                "minimize on close background tray",
                Self::disabled(self.toggle("Minimize on close", s.run_in_background, |s| &mut s.run_in_background, cx), !tray_works),
            ),
            (
                "pause on fullscreen apps games",
                self.toggle("Pause on fullscreen apps", s.pause_on_fullscreen, |s| &mut s.pause_on_fullscreen, cx),
            ),
        ];
        if self.tray.is_none() {
            rows.push((
                "system tray",
                div().text_xs().text_color(rgb(theme::muted())).child(
                    "No system tray in use (it needs a StatusNotifier host), so closing the window quits the app.",
                ),
            ));
        }
        rows
    }

    fn playback_rows(&self, cx: &mut Context<Self>) -> Vec<Row> {
        let s = &self.settings;
        let fps = self.setting_select(
            "fps-select",
            SettingMenu::Fps,
            format!("{} FPS", s.fps),
            FPS_CHOICES.iter().map(|fps| format!("{fps} FPS")).collect(),
            FPS_CHOICES.iter().position(|&fps| fps == s.fps).unwrap_or(usize::MAX),
            |s, i| s.fps = FPS_CHOICES[i],
            cx,
        );
        let scaling = self.setting_select(
            "scaling-select",
            SettingMenu::Scaling,
            s.scaling.label().to_string(),
            Scaling::ALL.iter().map(|scaling| scaling.label().to_string()).collect(),
            Scaling::ALL.iter().position(|&scaling| scaling == s.scaling).unwrap_or(usize::MAX),
            |s, i| s.scaling = Scaling::ALL[i],
            cx,
        );
        vec![
            ("maximum fps frame rate", row("Maximum FPS", fps)),
            ("default scaling fill fit stretch", row("Default scaling", scaling)),
            ("volume audio sound", row("Volume", self.volume_control(cx))),
            ("mute audio sound", self.live_toggle("Mute audio", s.mute_audio, |s| &mut s.mute_audio, cx)),
            (
                "don't mute when other apps play audio sound",
                self.live_toggle("Don't mute when other apps play audio", s.keep_playing_with_other_audio, |s| &mut s.keep_playing_with_other_audio, cx),
            ),
            ("audio reactive effects sound", self.live_toggle("Audio reactive effects", s.audio_reactive, |s| &mut s.audio_reactive, cx)),
            ("disable mouse interaction", self.toggle("Disable mouse interaction", s.disable_mouse, |s| &mut s.disable_mouse, cx)),
            ("disable parallax effect", self.toggle("Disable parallax effect", s.disable_parallax, |s| &mut s.disable_parallax, cx)),
            ("disable particle effects", self.toggle("Disable particle effects", s.disable_particles, |s| &mut s.disable_particles, cx)),
        ]
    }

    fn appearance_rows(&self, cx: &mut Context<Self>) -> Vec<Row> {
        let s = &self.settings;
        let theme_select = self.setting_select(
            "theme-select",
            SettingMenu::Theme,
            s.theme.label().to_string(),
            ThemeMode::ALL.iter().map(|mode| mode.label().to_string()).collect(),
            ThemeMode::ALL.iter().position(|&mode| mode == s.theme).unwrap_or(usize::MAX),
            |s, i| s.theme = ThemeMode::ALL[i],
            cx,
        );
        let grid_select = self.setting_select(
            "grid-select",
            SettingMenu::Grid,
            s.grid_size.label().to_string(),
            GridSize::ALL.iter().map(|size| size.label().to_string()).collect(),
            GridSize::ALL.iter().position(|&size| size == s.grid_size).unwrap_or(usize::MAX),
            |s, i| s.grid_size = GridSize::ALL[i],
            cx,
        );
        vec![
            ("theme light or dark system colors", row("Theme", theme_select)),
            ("grid size cards", row("Grid size", grid_select)),
            ("show compatibility dot", self.toggle("Show compatibility dot", s.show_compat_dot, |s| &mut s.show_compat_dot, cx)),
            ("animate gif previews", self.toggle("Animate GIF previews", s.animate_previews, |s| &mut s.animate_previews, cx)),
            ("notify playlist wallpaper titles notification", self.toggle("Notify playlist wallpaper titles", s.notify_playlist, |s| &mut s.notify_playlist, cx)),
            ("show status bar", self.toggle("Show status bar", s.show_status_bar, |s| &mut s.show_status_bar, cx)),
            ("background gradient", self.toggle("Background gradient", s.background_gradient, |s| &mut s.background_gradient, cx)),
            ("theme file colors sizes custom", self.theme_file_row(cx)),
            (
                "layout sidebar icon rail top tabs",
                self.segmented(
                    "layout",
                    "layers",
                    "Layout",
                    LayoutMode::ALL.iter().map(|layout| layout.label()).collect(),
                    LayoutMode::ALL.iter().position(|&layout| layout == s.layout).unwrap_or(0),
                    s.layout.description(),
                    |s, i| s.layout = LayoutMode::ALL[i],
                    cx,
                ),
            ),
            (
                "animations motion reduced off",
                self.segmented(
                    "motion",
                    "activity",
                    "Animations",
                    MotionMode::ALL.iter().map(|motion| motion.label()).collect(),
                    MotionMode::ALL.iter().position(|&motion| motion == s.motion).unwrap_or(0),
                    s.motion.description(),
                    |s, i| s.motion = MotionMode::ALL[i],
                    cx,
                ),
            ),
        ]
    }

    fn library_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Row> {
        let show = ghost_button("show-hidden", "eye-off", "Show").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_hidden(true);
            this.page = Page::Installed;
            this.popup = None;
            cx.notify();
        }));
        vec![
            ("hidden wallpapers show", row("Hidden wallpapers", div().child(show))),
            ("assets folder steam wallpaper engine path", self.assets_row(window, cx)),
        ]
    }

    fn compatibility_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Row> {
        let s = &self.settings;
        let scanning = self.scan.is_some();
        let mut start = primary_button("scan-new", Some("search"), "Scan");
        let mut rescan = ghost_button("rescan-all", "refresh", "Rescan all");
        let mut stop = ghost_button("stop-scan", "square", "Stop scan");
        // What cannot be pressed right now is dimmed.
        if scanning {
            start = start.opacity(0.4);
            rescan = rescan.opacity(0.4);
            stop = stop.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.stop_scan();
                cx.notify();
            }));
        } else {
            start = start.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.start_scan(false);
                cx.notify();
            }));
            rescan = rescan.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.start_scan(true);
                cx.notify();
            }));
            stop = stop.opacity(0.4);
        }
        let logs = ghost_button("open-logs", "terminal", "Open logs").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_logs = !this.show_logs;
            cx.notify();
        }));
        let scan = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().flex_wrap().gap_2().child(start).child(rescan).child(stop).child(logs))
            .child(div().text_xs().text_color(rgb(theme::muted())).child("Test each wallpaper for compatibility issues"))
            .child(self.compat_summary());

        let workers = s.scan_workers;
        let step = |id: &'static str, icon_name: &'static str, delta: isize, cx: &mut Context<Self>| {
            icon_button(id, icon_name).border_1().border_color(rgb(theme::line())).rounded_lg().on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.settings.scan_workers = this.settings.scan_workers.saturating_add_signed(delta).clamp(1, MAX_SCAN_WORKERS);
                    this.save_settings();
                    cx.notify();
                },
            ))
        };
        let parallel = row_with(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child("Parallel tests")
                .child(div().text_xs().text_color(rgb(theme::muted())).child("Wallpapers tested at once (the next scan uses it). More is faster but heavier.")),
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(step("workers-less", "minus", -1, cx))
                .child(div().w(px(24.)).flex().justify_center().child(workers.to_string()))
                .child(step("workers-more", "plus", 1, cx)),
        );
        let only_new = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.toggle("Only test new or changed wallpapers", s.scan_only_new, |s| &mut s.scan_only_new, cx))
            .child(div().text_xs().text_color(rgb(theme::muted())).child(
                "Results are saved, so \"Scan\" skips what was tested after its last change. \"Rescan all\" tests \
                 everything again. Results you set by hand are never replaced.",
            ));

        let field = text_field("window-size", &self.window_size_focus, &self.window_size_draft, "1920x1080", 140., window)
            .h(px(38.))
            .flex()
            .items_center()
            .bg(rgb(theme::raised()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    this.commit_window_size();
                } else {
                    edit_text(&mut this.window_size_draft, event, 11);
                }
                cx.notify();
            }));
        let save = icon_button("window-size-save", "check").border_1().border_color(rgb(theme::line())).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.commit_window_size();
                cx.notify();
            },
        ));
        let size = Self::disabled(
            row_with(
                div().child("Window size").child(div().text_xs().text_color(rgb(theme::muted())).child("Optional, like 1920x1080")),
                div().flex().items_center().gap_2().child(field).child(save),
            ),
            !s.window_mode,
        );
        vec![
            ("scan all wallpapers rescan compatibility test logs", scan),
            ("parallel tests scan workers", parallel),
            ("only test new or changed wallpapers scan", only_new),
            ("run in window mode", self.toggle("Run in window mode", s.window_mode, |s| &mut s.window_mode, cx)),
            ("window size", size),
        ]
    }

    fn shortcut_rows() -> Vec<Row> {
        [
            ("Switch page", "Ctrl+1 to Ctrl+5"),
            ("Search Installed", "Ctrl+F"),
            ("Next / previous control", "Tab / Shift+Tab"),
            ("Press control", "Enter or Space"),
            ("Move in grids", "Arrows, Home, End"),
            ("Scroll panel", "PageUp / PageDown"),
            ("Close", "Esc"),
        ]
        .into_iter()
        .map(|(what, keys)| {
            let keys = div().font_family("monospace").child(keys);
            ("shortcuts keyboard keys", row(what, keys))
        })
        .collect()
    }

    fn section_rows(&self, section: usize, window: &Window, cx: &mut Context<Self>) -> Vec<Row> {
        match section {
            0 => self.startup_rows(cx),
            1 => self.playback_rows(cx),
            2 => self.appearance_rows(cx),
            3 => self.library_rows(window, cx),
            4 => self.compatibility_rows(window, cx),
            _ => Self::shortcut_rows(),
        }
    }

    /// The card of one section.
    fn section_card(title: &'static str, rows: Vec<Row>, width: f32) -> Div {
        let title = if title == "Shortcuts" { "Keyboard shortcuts" } else { title };
        // The room inside the padding and the border, halved when there is enough for two columns.
        let inner = width - 34.;
        let two = width >= TWO_COLUMNS_FROM;
        // Whether the next half-width row lands on the right. A wide row starts over on the left.
        let mut right = false;
        let cells: Vec<Div> = rows
            .into_iter()
            .map(|(words, row)| {
                let wide = !two || WIDE_ROWS.iter().any(|start| words.starts_with(start));
                // The line between the columns belongs to the cell, so a dimmed row does not dim it.
                let cell = div()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .py(px(5.))
                    .w(px(if wide { inner } else { inner / 2. }))
                    .child(row.min_h(px(32.)));
                if wide {
                    right = false;
                    return cell;
                }
                let on_right = right;
                right = !right;
                if on_right {
                    cell.pl(px(COLUMN_PAD))
                } else {
                    cell.pr(px(COLUMN_PAD)).border_r_1().border_color(rgb(theme::line()))
                }
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(10.))
            .p_4()
            .w_full()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .child(div().text_base().font_weight(FontWeight::BOLD).child(title))
            .child(div().flex().flex_wrap().children(cells))
    }

    pub(crate) fn settings_page(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let query = self.settings_query.trim().to_lowercase();
        let page = (f32::from(window.viewport_size().width) - theme::nav_width() - 40.).min(PAGE_W);
        let compact = page < COMPACT_BELOW;
        let card = if compact { page } else { page - NAV_W - theme::GAP };
        let search = text_field("settings-search", &self.settings_focus, &self.settings_query, "Search settings", 260., window)
            .flex_1()
            .min_w_0()
            .h(px(38.))
            .flex()
            .items_center()
            .bg(rgb(theme::raised()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if edit_text(&mut this.settings_query, event, 40) {
                    this.popup = None;
                    cx.notify();
                }
            }));
        let reset = ghost_button("reset-settings", "rotate-ccw", "Reset to defaults").on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.reset_settings();
                cx.notify();
            },
        ));
        let header = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .gap_2()
            .child(page_title("Settings"))
            .child(search)
            .child(reset);

        let nav = div()
            .flex()
            .flex_none()
            .gap_1()
            .map(|nav| if compact { nav.flex_row().flex_wrap() } else { nav.flex_col().w(px(NAV_W)) })
            .children(SECTIONS.iter().enumerate().map(|(i, &label)| {
            // While searching, every section is listed, so none is marked.
            let on = query.is_empty() && self.settings_section == i;
            div()
                .id(("settings-section", i))
                .keyboard()
                .h(px(40.))
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .whitespace_nowrap()
                .rounded_lg()
                .cursor_pointer()
                .when(on, |item| item.bg(rgb(theme::accent_soft())).text_color(rgb(theme::accent())))
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon(SECTION_ICONS[i], 16., if on { theme::accent() } else { theme::fg() }))
                .child(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings_section = i;
                    this.settings_query.clear();
                    this.popup = None;
                    this.settings_scroll.set_offset(gpui::point(px(0.), px(0.)));
                    cx.notify();
                }))
        }));

        let cards: Vec<Div> = if query.is_empty() {
            let section = self.settings_section.min(SECTIONS.len() - 1);
            vec![Self::section_card(SECTIONS[section], self.section_rows(section, window, cx), card)]
        } else {
            (0..SECTIONS.len())
                .filter_map(|section| {
                    let mut rows = self.section_rows(section, window, cx);
                    rows.retain(|(words, _)| words.contains(&query));
                    (!rows.is_empty()).then(|| Self::section_card(SECTIONS[section], rows, card))
                })
                .collect()
        };
        let none = cards.is_empty().then(|| div().text_color(rgb(theme::muted())).child("No setting matches."));
        let note = div().flex_none().text_xs().text_color(rgb(theme::muted())).child(
            "Saved automatically in ~/.config/lwe-gpui/settings.json. Audio changes apply right away, other renderer \
             options the next time you press Apply. steam_user (for steamcmd downloads) is edited in the file.",
        );
        let content = div()
            .id("settings-content")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.settings_scroll)
            .flex()
            .flex_col()
            .gap_3()
            .children(none)
            .children(cards)
            .child(note);

        div()
            .id("settings")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .w_full()
            .max_w(px(PAGE_W + 40.))
            .mx_auto()
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(compact, |body| body.flex_col())
                    .gap(px(theme::GAP))
                    .child(nav)
                    .child(content),
            )
    }
}
