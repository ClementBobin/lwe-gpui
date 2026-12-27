use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, KeyDownEvent, Stateful, Window, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{Popup, SettingMenu, Shell},
    theme,
    types::{Compat, GridSize, LayoutMode, MAX_SCAN_WORKERS, MotionMode, Page, Scaling, Settings, ThemeMode, parse_size, startup::StartupMode},
    ui::{
        button, edit_text, ghost_button, heading, icon, icon_button, popup_item, row, row_with, settings_card, switch, text_field,
    },
};

const FPS_CHOICES: [u32; 4] = [30, 60, 90, 144];

/// Window width below which the two columns become one.
const TWO_COLUMNS_FROM: f32 = 900.;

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
        switch(id, on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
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
            .h(px(30.))
            .px_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if open { theme::accent() } else { theme::line() }))
            .bg(rgb(theme::bg()))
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
                    .top_9()
                    .right_0()
                    .w(px(150.))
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

    /// The three icon buttons of "Grid size".
    fn grid_size_choice(&self, cx: &mut Context<Self>) -> Div {
        div().flex().gap_1().children(GridSize::ALL.iter().enumerate().map(|(i, &size)| {
            let on = self.settings.grid_size == size;
            div()
                .id(("grid-size", i))
                .keyboard()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if on { theme::raised() } else { theme::card() }))
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon(size.icon(), 15., if on { theme::fg() } else { theme::muted() }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.grid_size = size;
                    this.save_settings();
                    cx.notify();
                }))
        }))
    }

    /// A row of exclusive choices, with a line under it saying what the picked one does.
    fn segmented(
        &self,
        id: &'static str,
        title: &'static str,
        labels: Vec<&'static str>,
        current: usize,
        note: &'static str,
        pick: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> Div {
        let choices = labels.into_iter().enumerate().map(|(i, label)| {
            button((id, i), label, i == current).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                pick(&mut this.settings, i);
                this.save_settings();
                cx.notify();
            }))
        });
        div()
            .flex()
            .flex_col()
            .justify_center()
            .gap_2()
            .child(row_with(title, div().flex().flex_wrap().gap_1().children(choices)))
            .child(div().text_xs().text_color(rgb(theme::muted())).child(note))
    }

    fn volume_control(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(self.volume_slider("settings-volume", self.settings.volume, 160., |this, value| this.settings.volume = value, cx))
            .child(div().w(px(44.)).text_right().text_color(rgb(theme::muted())).child(format!("{}%", self.settings.volume)))
    }

    /// A label with a small chevron; clicking it opens or closes the rows under it.
    fn expander(&self, id: &'static str, label: &'static str, open: bool, toggle: fn(&mut Shell), cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .keyboard()
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .child(label)
            .child(icon(if open { "chevron-up" } else { "chevron-down" }, 13., theme::muted()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                toggle(this);
                cx.notify();
            }))
    }

    fn general_card(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let s = &self.settings;
        let tray_works = s.tray_enabled && self.tray.is_some();
        // The tray is created when the app starts, so a change of the switch waits for a restart.
        let restart_needed = s.tray_enabled != self.tray.is_some();

        let tray_label = div()
            .flex()
            .flex_col()
            .child(self.expander("tray-expand", "Enable system tray", self.tray_expanded, |this| this.tray_expanded = !this.tray_expanded, cx))
            .children(restart_needed.then(|| {
                div().text_xs().text_color(rgb(theme::muted())).child("Takes effect the next time the app starts")
            }));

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
                None => "Nothing chosen yet: open Displays, pick a wallpaper or playlist in \"Apply to displays\" and press \"Start with this at launch\".".to_string(),
            },
        };
        let mut rows = vec![
            row("On startup, play", startup_select),
            div().text_xs().text_color(rgb(theme::muted())).child(startup_note),
            self.toggle("Pause on fullscreen apps", s.pause_on_fullscreen, |s| &mut s.pause_on_fullscreen, cx),
            self.toggle_then(
                "Launch on startup",
                s.launch_on_startup,
                |s| &mut s.launch_on_startup,
                |this| this.sync_autostart(),
                cx,
            ),
            row_with(tray_label, self.switch_for("Enable system tray", s.tray_enabled, |s| &mut s.tray_enabled, false, None, cx)),
        ];
        let hidden_wallpapers = ghost_button("show-hidden", "eye", "Show").on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.show_hidden(true);
                this.page = Page::Installed;
                this.popup = None;
                cx.notify();
            },
        ));
        rows.push(row("Hidden wallpapers", div().child(hidden_wallpapers)));
        if self.tray_expanded {
            rows.push(Self::disabled(
                self.toggle_then(
                    "Minimize on startup",
                    s.minimize_on_startup,
                    |s| &mut s.minimize_on_startup,
                    |this| this.sync_autostart(),
                    cx,
                ),
                !s.tray_enabled,
            ));
        }
        rows.push(self.assets_row(window, cx));
        rows.push(Self::disabled(
            self.toggle("Minimize on close", s.run_in_background, |s| &mut s.run_in_background, cx),
            !tray_works,
        ));
        if self.tray.is_none() {
            rows.push(div().text_xs().text_color(rgb(theme::muted())).child(
                "No system tray in use (it needs a StatusNotifier host), so closing the window quits the app.",
            ));
        }
        settings_card("settings", "General", "App behavior and startup", rows)
    }

    /// The summary line of the compatibility card: counts by result, or the scan's progress.
    fn compat_summary(&self, cx: &mut Context<Self>) -> Div {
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
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(rgb(theme::bg()))
            .child(text)
            .child(
                div()
                    .id("open-logs")
                    .keyboard()
                    .p_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(icon("file-text", 14., theme::muted()))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show_logs = !this.show_logs;
                        cx.notify();
                    })),
            )
    }

    fn compatibility_card(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let s = &self.settings;
        let action = if self.scan.is_some() {
            div().child(ghost_button("stop-scan", "square", "Stop").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.stop_scan();
                cx.notify();
            })))
        } else {
            div()
                .flex()
                .gap_2()
                .child(ghost_button("scan-new", "scan", "Scan").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.start_scan(false);
                    cx.notify();
                })))
                .child(ghost_button("rescan-all", "refresh", "Rescan all").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.start_scan(true);
                    cx.notify();
                })))
        };
        let scan = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child("Scan all wallpapers")
                            .child(div().text_xs().text_color(rgb(theme::muted())).child("Test each wallpaper for compatibility issues")),
                    )
                    .child(action),
            )
            .child(self.compat_summary(cx));

        let window_label = self.expander(
            "window-expand",
            "Run in window mode",
            self.window_expanded,
            |this| this.window_expanded = !this.window_expanded,
            cx,
        );
        let scan_label = div().flex().flex_col().child(self.expander(
            "scan-expand",
            "Scan options",
            self.scan_expanded,
            |this| this.scan_expanded = !this.scan_expanded,
            cx,
        ));
        let mut rows = vec![scan, scan_label];
        if self.scan_expanded {
            let workers = s.scan_workers;
            let step = |id: &'static str, icon_name: &'static str, delta: isize, cx: &mut Context<Self>| {
                icon_button(id, icon_name).border_1().border_color(rgb(theme::line())).rounded_lg().on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.settings.scan_workers =
                            this.settings.scan_workers.saturating_add_signed(delta).clamp(1, MAX_SCAN_WORKERS);
                        this.save_settings();
                        cx.notify();
                    },
                ))
            };
            rows.push(row_with(
                div()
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
            ));
            rows.push(self.toggle("Only test new or changed wallpapers", s.scan_only_new, |s| &mut s.scan_only_new, cx));
            rows.push(div().text_xs().text_color(rgb(theme::muted())).child(
                "Results are saved, so \"Scan\" skips what was tested after its last change. \"Rescan all\" overrides \
                 that and tests everything again. Results you set by hand are never replaced.",
            ));
        }
        rows.push(row_with(window_label, self.switch_for("Run in window mode", s.window_mode, |s| &mut s.window_mode, false, None, cx)));
        if self.window_expanded {
            let field = text_field("window-size", &self.window_size_focus, &self.window_size_draft, "1920x1080", 110., window)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "enter" {
                        this.commit_window_size();
                    } else {
                        edit_text(&mut this.window_size_draft, event, 11);
                    }
                    cx.notify();
                }));
            let save = div()
                .id("window-size-save")
                .keyboard()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .border_1()
                .border_color(rgb(theme::line()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon("check", 15., theme::muted()))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.commit_window_size();
                    cx.notify();
                }));
            rows.push(Self::disabled(
                row_with(
                    div().child("Window size").child(div().text_xs().text_color(rgb(theme::muted())).child("Optional, like 1920x1080")),
                    div().flex().items_center().gap_2().child(field).child(save),
                ),
                !s.window_mode,
            ));
        }
        settings_card("shield-check", "Compatibility", "Test wallpapers for Linux compatibility", rows)
    }

    /// "Assets folder": where Wallpaper Engine's `assets` are, when the renderer cannot find them.
    fn assets_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let field = text_field("assets-dir", &self.assets_focus, &self.assets_draft, "Automatic", 220., window)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    this.commit_assets();
                } else {
                    edit_text(&mut this.assets_draft, event, 200);
                }
                cx.notify();
            }));
        let save = div()
            .id("assets-dir-save")
            .keyboard()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::line()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon("check", 15., theme::muted()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.commit_assets();
                cx.notify();
            }));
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
            .child(row_with(
                div().child("Assets folder"),
                div().flex().items_center().gap_2().child(field).child(save),
            ))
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

    fn audio_card(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.settings;
        settings_card(
            "volume-2",
            "Audio",
            "Volume and audio processing",
            vec![
                row("Volume", self.volume_control(cx)),
                self.live_toggle("Mute audio", s.mute_audio, |s| &mut s.mute_audio, cx),
                self.live_toggle(
                    "Don't mute when other apps play audio",
                    s.keep_playing_with_other_audio,
                    |s| &mut s.keep_playing_with_other_audio,
                    cx,
                ),
                self.live_toggle("Audio reactive effects", s.audio_reactive, |s| &mut s.audio_reactive, cx),
            ],
        )
    }

    fn display_card(&self, cx: &mut Context<Self>) -> Div {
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
        settings_card(
            "monitor",
            "Display",
            "Default display behavior",
            vec![
                row("Maximum FPS", fps),
                row("Default scaling", scaling),
                self.toggle("Disable mouse interaction", s.disable_mouse, |s| &mut s.disable_mouse, cx),
                self.toggle("Disable parallax effect", s.disable_parallax, |s| &mut s.disable_parallax, cx),
                self.toggle("Disable particle effects", s.disable_particles, |s| &mut s.disable_particles, cx),
            ],
        )
    }

    fn appearance_card(&self, cx: &mut Context<Self>) -> Div {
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
        settings_card(
            "palette",
            "Appearance",
            "Theme and visual preferences",
            vec![
                self.segmented(
                    "layout",
                    "Layout",
                    LayoutMode::ALL.iter().map(|layout| layout.label()).collect(),
                    LayoutMode::ALL.iter().position(|&layout| layout == s.layout).unwrap_or(0),
                    s.layout.description(),
                    |s, i| s.layout = LayoutMode::ALL[i],
                    cx,
                ),
                row("Theme", theme_select),
                self.segmented(
                    "motion",
                    "Animations",
                    MotionMode::ALL.iter().map(|motion| motion.label()).collect(),
                    MotionMode::ALL.iter().position(|&motion| motion == s.motion).unwrap_or(0),
                    s.motion.description(),
                    |s, i| s.motion = MotionMode::ALL[i],
                    cx,
                ),
                self.toggle("Show compatibility dot", s.show_compat_dot, |s| &mut s.show_compat_dot, cx),
                self.toggle("Animate GIF previews", s.animate_previews, |s| &mut s.animate_previews, cx),
                row("Grid size", self.grid_size_choice(cx)),
                self.toggle("Notify playlist wallpaper titles", s.notify_playlist, |s| &mut s.notify_playlist, cx),
                self.toggle("Show status bar", s.show_status_bar, |s| &mut s.show_status_bar, cx),
                self.toggle("Background gradient", s.background_gradient, |s| &mut s.background_gradient, cx),
            ],
        )
    }

    pub(crate) fn settings_page(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let wide = f32::from(window.viewport_size().width) >= TWO_COLUMNS_FROM + theme::nav_width();
        let column = || div().flex_1().min_w_0().flex().flex_col().gap_4();

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_3()
            .child(div().flex_1().min_w_0().child(heading(
                "Settings",
                "Configure global application preferences. Saved automatically; audio changes apply right away, \
                 other renderer options the next time you press Apply.",
            )))
            .child(ghost_button("reset-settings", "rotate-ccw", "Reset to Defaults").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.reset_settings();
                    cx.notify();
                },
            )));

        let columns = if wide {
            div()
                .flex()
                .items_start()
                .gap_4()
                .child(column().child(self.general_card(window, cx)).child(self.compatibility_card(window, cx)).child(self.audio_card(cx)))
                .child(column().child(self.display_card(cx)).child(self.appearance_card(cx)))
        } else {
            column()
                .child(self.general_card(window, cx))
                .child(self.compatibility_card(window, cx))
                .child(self.audio_card(cx))
                .child(self.display_card(cx))
                
                .child(self.appearance_card(cx))
        };

        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.settings_scroll)
            .flex()
            .flex_col()
            .gap_4()
            .p(px(theme::PAGE_PAD))
            .child(header)
            .child(columns)
            .child(div().text_color(rgb(theme::muted())).child(
                "Saved in ~/.config/lwe-gpui/settings.json. steam_user (for \
                 steamcmd downloads) is edited there.",
            ))
    }
}
