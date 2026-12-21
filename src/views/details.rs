use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, DetailsMenu, Shell},
    system::meta::format_size,
    theme,
    types::{Compat, Scaling, WallpaperOverride},
    ui::{artwork, close_button, fact_icon, icon, row, switch, tooltip},
};

/// A divider line between the blocks of the panel.
fn divider() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line()))
}

/// A bordered selector button that opens an inline list.
fn select(id: &'static str, open: bool, content: Div) -> Stateful<Div> {
    div()
        .id(id)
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
        .child(content)
        .child(icon(if open { "chevron-up" } else { "chevron-down" }, 13., theme::muted()))
}

/// One line of an inline list.
fn option(id: (&'static str, usize), selected: bool, content: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_3()
        .h(px(30.))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(content)
        .children(selected.then(|| icon("check", 13., theme::accent())))
}

fn dot(color: u32) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(rgb(color))
}

impl Shell {
    /// The side panel for the selected wallpaper.
    pub(crate) fn details(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let key = wallpaper.key();
        let overrides = self.overrides.get(&key).cloned().unwrap_or_default();
        let meta = self.meta.get(&key);
        let playing_anywhere = self.screens.iter().any(|&(_, w)| w == index);

        let cover = div()
            .relative()
            .h(px(theme::DETAILS_WIDTH - 32.))
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
<<<<<<< HEAD
            .child(artwork(wallpaper, index))
            .child(
                div().absolute().top_2().right_2().child(
                    icon_button("close", "x")
                        .size(px(28.))
                        .rounded_full()
                        .bg(hsla(0., 0., 0., 0.55))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.selected = None;
                            this.menu = None;
                            this.popup = None;
                            cx.notify();
                        })),
                ),
            );
=======
            .child(artwork(wallpaper, index));

        // Outside the scrolling part, so it stays put whatever the scroll position.
        let close = close_button("close").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.selected = None;
            this.menu = None;
            this.popup = None;
            this.uninstall_armed = None;
            cx.notify();
        }));
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289

        let title = div()
            .flex()
            .flex_col()
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(wallpaper.title.clone()))
            .child(div().text_color(rgb(theme::muted())).child(format!("by {}", wallpaper.author)));

<<<<<<< HEAD
        // Apply with its monitor chevron, and Stop.
=======
        // Uninstall: the first press arms it (the icon turns red), the second one deletes the folder.
        // Placeholder wallpapers have no folder, so they get no button.
        let armed = self.uninstall_armed.as_deref() == Some(key.as_str());
        let uninstall = wallpaper.dir.is_some().then(|| {
            div()
                .id("uninstall")
                .size(px(32.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .border_1()
                .border_color(rgb(if armed { theme::red_border() } else { theme::line() }))
                .bg(rgb(if armed { theme::red_bg() } else { theme::card() }))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon("trash", 14., if armed { theme::red() } else { theme::muted() }))
                .tooltip(tooltip(if armed { "Click again to delete the files" } else { "Uninstall" }))
                .on_click(cx.listener({
                    let key = key.clone();
                    move |this, _: &ClickEvent, _, cx| {
                        if this.uninstall_armed.as_deref() == Some(key.as_str()) {
                            this.uninstall(index, cx);
                        } else {
                            this.uninstall_armed = Some(key.clone());
                            cx.notify();
                        }
                    }
                }))
        });

        // Apply with its monitor chevron, Stop and Uninstall.
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
        let apply_row = div()
            .flex()
            .gap_1()
            .child(self.apply_button(ApplyTarget::Wallpaper(index), cx).flex_1())
            .child(
                div()
                    .id("stop")
                    .size(px(32.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(if playing_anywhere { theme::red_border() } else { theme::line() }))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(icon("square", 14., if playing_anywhere { theme::red() } else { theme::muted() }))
                    .tooltip(tooltip("Stop"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let screens: Vec<String> =
                            this.screens.iter().filter(|&&(_, w)| w == index).map(|(s, _)| s.clone()).collect();
                        for screen in screens {
                            this.stop_screen(&screen);
                        }
                        cx.notify();
                    })),
<<<<<<< HEAD
            );
=======
            )
            .children(uninstall);
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289

        // Type / Resolution / Size.
        let mut kind = wallpaper.kind.clone();
        if let Some(first) = kind.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let resolution = meta
            .and_then(|m| m.resolution)
            .map_or("N/A".to_string(), |(width, height)| format!("{width}x{height}"));
        let mut facts = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(fact_icon("layers", "Type", kind))
            .child(fact_icon("monitor", "Resolution", resolution));
        if let Some(size) = meta.map(|m| m.size_bytes).filter(|&b| b > 0) {
            facts = facts.child(fact_icon("hard-drive", "Size", format_size(size)));
        }

        // Tags as chips.
        let tags: Vec<&str> = wallpaper.tags.split(',').map(str::trim).filter(|t| !t.is_empty()).collect();
        let tags_block = (!tags.is_empty()).then(|| {
            div().flex().flex_col().gap_2().child(div().text_color(rgb(theme::muted())).child("Tags")).child(
                div().flex().flex_wrap().gap_1().children(tags.into_iter().map(|tag| {
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .text_xs()
                        .bg(rgb(theme::raised()))
                        .border_1()
                        .border_color(rgb(theme::line()))
                        .child(tag.to_string())
                })),
            )
        });

        let compat_block = self.compat_block(&key, cx);
        let settings_block = self.wallpaper_settings(index, &key, &overrides, cx);

        div()
            .id("details-panel")
            .relative()
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(theme::card()))
            .border_l_1()
<<<<<<< HEAD
            .border_color(rgb(theme::LINE))
            .child(cover)
            .child(title)
            .child(apply_row)
            .child(divider())
            .child(facts)
            .children(tags_block)
            .child(divider())
            .child(compat_block)
            .child(divider())
            .child(settings_block)
=======
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .id("details-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .child(cover)
                    .child(title)
                    .child(apply_row)
                    .child(divider())
                    .child(facts)
                    .children(tags_block)
                    .child(divider())
                    .child(compat_block)
                    .child(divider())
                    .child(settings_block),
            )
            .child(close)
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
    }

    /// The Compatibility row: a status selector and, for automatic results, what was found.
    fn compat_block(&self, key: &str, cx: &mut Context<Self>) -> Div {
        let record = self.compat.get(key);
        let status = record.map_or(Compat::Unknown, |r| r.status);
        let open = self.menu == Some(DetailsMenu::Compat);

        let selector = select(
            "compat-select",
            open,
            div().flex().items_center().gap_2().child(dot(status.color())).child(status.label()),
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.menu = if this.menu == Some(DetailsMenu::Compat) { None } else { Some(DetailsMenu::Compat) };
            cx.notify();
        }));

        let list = open.then(|| {
            div().flex().flex_col().p_1().rounded_lg().bg(rgb(theme::bg())).border_1().border_color(rgb(theme::line())).children(
                Compat::ALL.iter().enumerate().map(|(i, &option_status)| {
                    let key = key.to_string();
                    option(
                        ("compat-option", i),
                        option_status == status,
                        div().flex().items_center().gap_2().child(dot(option_status.color())).child(option_status.label()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_compat(&key, option_status);
                        this.menu = None;
                        cx.notify();
                    }))
                }),
            )
        });

        // What the automatic test found, so the status is not a mystery.
        let findings = record.filter(|r| !r.manual && !r.errors.is_empty()).map(|r| {
            div().flex().flex_col().gap_1().text_xs().text_color(rgb(theme::muted())).children(
                r.errors.iter().take(3).map(|line| div().truncate().child(line.clone())),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(rgb(theme::muted()))
                            .child(icon("shield-check", 14., theme::muted()))
                            .child("Compatibility"),
                    )
                    .child(selector),
            )
            .children(list)
            .children(findings)
    }

    /// The collapsible "Settings" block: this wallpaper's overrides of the global settings.
    fn wallpaper_settings(&self, index: usize, key: &str, current: &WallpaperOverride, cx: &mut Context<Self>) -> Div {
        let global = &self.settings;
        let scaling = current.scaling.unwrap_or(global.scaling);
        let volume = current.volume.unwrap_or(global.volume);
        let muted = current.muted.unwrap_or(global.mute_audio);
        let reactive = current.reactive.unwrap_or(global.audio_reactive);
        let no_mouse = current.disable_mouse.unwrap_or(global.disable_mouse);
        let no_parallax = current.disable_parallax.unwrap_or(global.disable_parallax);

        let header = div()
            .id("settings-toggle")
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(rgb(theme::muted()))
                    .child(icon("settings", 14., theme::muted()))
                    .child("Settings"),
            )
            .child(icon(if self.settings_open { "chevron-up" } else { "chevron-down" }, 14., theme::muted()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.settings_open = !this.settings_open;
                cx.notify();
            }));
        if !self.settings_open {
            return div().child(header);
        }

        // A switch that stores an override for this wallpaper.
        let toggle = |id: &'static str, label: &'static str, on: bool, change: fn(&mut WallpaperOverride, bool), cx: &mut Context<Self>| {
            let key = key.to_string();
            row(
                label,
                switch(id, on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_override(&key, |o| change(o, !on));
                    this.commit_playback();
                    cx.notify();
                })),
            )
        };

        let scaling_open = self.menu == Some(DetailsMenu::Scaling);
        let scaling_select = select("scaling-select", scaling_open, div().child(scaling.label())).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.menu = if this.menu == Some(DetailsMenu::Scaling) { None } else { Some(DetailsMenu::Scaling) };
                cx.notify();
            },
        ));
        let scaling_list = scaling_open.then(|| {
            div().flex().flex_col().p_1().rounded_lg().bg(rgb(theme::bg())).border_1().border_color(rgb(theme::line())).children(
                Scaling::ALL.iter().enumerate().map(|(i, &choice)| {
                    let key = key.to_string();
                    option(("scaling-option", i), choice == scaling, div().child(choice.label())).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.set_override(&key, |o| o.scaling = Some(choice));
                            this.menu = None;
                            this.commit_playback();
                            cx.notify();
                        },
                    ))
                }),
            )
        });

        let volume_key = key.to_string();
        let volume_row = row(
            "Volume",
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(self.volume_slider(
                    "wallpaper-volume",
                    volume,
                    104.,
                    move |this, value| this.set_override(&volume_key, |o| o.volume = Some(value)),
                    cx,
                ))
                .child(
                    div()
                        .w(px(48.))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .text_color(rgb(if current.volume.is_some() { theme::fg() } else { theme::muted() }))
                        .child(format!("{volume}%")),
                ),
        );

        // Same wallpaper on several monitors: say which one has the sound.
        let plan = self.audio_plan();
        let showing: Vec<&(String, usize, bool)> = plan.iter().filter(|(_, w, _)| *w == index).collect();
        let shared = (showing.len() > 1).then(|| {
            let owner = showing.iter().find(|(_, _, silent)| !silent).map(|(name, _, _)| name.clone()).unwrap_or_default();
            div().text_xs().text_color(rgb(theme::muted())).child(format!(
                "Playing on {} monitors. Only {owner} has sound, so it is not doubled.",
                showing.len()
            ))
        });

        let reset = (!current.is_empty()).then(|| {
            let key = key.to_string();
            div()
                .id("reset-overrides")
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .h(px(32.))
                .rounded_lg()
                .cursor_pointer()
                .text_color(rgb(theme::muted()))
                .hover(|style| style.bg(rgb(theme::raised())).text_color(rgb(theme::fg())))
                .child(icon("rotate-ccw", 14., theme::muted()))
                .child("Reset to Global Defaults")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.overrides.remove(&key);
                    this.commit_playback();
                    cx.notify();
                }))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::muted()))
                    .child("Override global settings for this wallpaper. Unset values use global defaults."),
            )
            .child(row("Scaling", scaling_select))
            .children(scaling_list)
            .child(volume_row)
            .child(toggle("wp-mute", "Mute", muted, |o, v| o.muted = Some(v), cx))
            .child(toggle("wp-reactive", "Audio reactive effects", reactive, |o, v| o.reactive = Some(v), cx))
            .child(toggle("wp-mouse", "Disable mouse interaction", no_mouse, |o, v| o.disable_mouse = Some(v), cx))
            .child(toggle("wp-parallax", "Disable parallax effect", no_parallax, |o, v| o.disable_parallax = Some(v), cx))
            .children(shared)
            .children(reset)
    }
}
