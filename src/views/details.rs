use gpui::{ClickEvent, Context, Div, ElementId, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, DetailsMenu, Shell},
    system::meta::format_size,
    theme,
    types::{
        Compat, Scaling, WallpaperOverride,
        properties::{Kind, Property, bool_text, number_text},
    },
    ui::{artwork, close_button, fact_icon, icon, row, row_with, stepper, switch, tooltip},
};

/// A divider line between the blocks of the panel.
fn divider() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line()))
}

/// A bordered selector button that opens an inline list.
fn select(id: impl Into<ElementId>, open: bool, content: Div) -> Stateful<Div> {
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
            .child(artwork(wallpaper, index, self.settings.animate_previews));

        // Outside the scrolling part, so it stays put whatever the scroll position.
        let close = close_button("close").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.selected = None;
            this.menu = None;
            this.popup = None;
            this.uninstall_armed = None;
            cx.notify();
        }));

        let title = div()
            .flex()
            .flex_col()
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(wallpaper.title.clone()))
            .child(div().text_color(rgb(theme::muted())).child(format!("by {}", wallpaper.author)));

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

        // Hide (or show again): the wallpaper leaves the grid and the random picks, nothing is deleted.
        let is_hidden = self.hidden.contains(&key);
        let hide = div()
            .id("hide")
            .size(px(32.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::line()))
            .bg(rgb(theme::card()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon(if is_hidden { "eye" } else { "eye-off" }, 14., theme::muted()))
            .tooltip(tooltip(if is_hidden { "Show again" } else { "Hide from the library" }))
            .on_click(cx.listener({
                let key = key.clone();
                move |this, _: &ClickEvent, _, cx| {
                    this.set_hidden_for(vec![key.clone()], !is_hidden);
                    cx.notify();
                }
            }));

        // Apply with its monitor chevron, Stop, Hide and Uninstall.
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
            )
            .child(hide)
            .children(uninstall);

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
        let properties_block = self.properties_block(&key, &overrides, cx);

        div()
            .id("details-panel")
            .relative()
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(theme::card()))
            .border_l_1()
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
                    .child(settings_block)
                    .children(properties_block.map(|block| div().flex().flex_col().gap_3().child(divider()).child(block))),
            )
            .child(close)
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

    /// The collapsible "Properties" block: what the wallpaper's author made adjustable. Each
    /// change is stored in this wallpaper's overrides and passed with `--set-property`.
    fn properties_block(&self, key: &str, current: &WallpaperOverride, cx: &mut Context<Self>) -> Option<Div> {
        let found = self.properties.get(key)?;
        if found.items.is_empty() && found.unsupported == 0 {
            return None;
        }
        let header = div()
            .id("properties-toggle")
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
                    .child(icon("sliders-horizontal", 14., theme::muted()))
                    .child("Properties"),
            )
            .child(icon(if self.properties_open { "chevron-up" } else { "chevron-down" }, 14., theme::muted()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.properties_open = !this.properties_open;
                cx.notify();
            }));
        if !self.properties_open {
            return Some(div().child(header));
        }

        let mut body = div().flex().flex_col().gap_3();
        for (i, property) in found.items.iter().enumerate() {
            body = body.child(self.property_row(i, property, key, current, cx));
            if let (Kind::Combo { options, .. }, true) = (&property.kind, self.menu == Some(DetailsMenu::Property(i))) {
                let chosen = current.properties.get(&property.key).cloned().unwrap_or_else(|| property.default_text());
                body = body.child(
                    div().flex().flex_col().p_1().rounded_lg().bg(rgb(theme::bg())).border_1().border_color(rgb(theme::line())).children(
                        options.iter().enumerate().map(|(j, (label, value))| {
                            let (wallpaper, name, value_to_set, default) =
                                (key.to_string(), property.key.clone(), value.clone(), property.default_text());
                            option(("property-option", j), *value == chosen, div().child(label.clone())).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.set_property(&wallpaper, &name, value_to_set.clone(), &default);
                                    this.menu = None;
                                    this.commit_playback();
                                    cx.notify();
                                },
                            ))
                        }),
                    ),
                );
            }
        }
        let note = (found.unsupported > 0).then(|| {
            div().text_xs().text_color(rgb(theme::muted())).child(format!(
                "{} more (colors, text, textures) cannot be edited here yet.",
                found.unsupported
            ))
        });
        let reset = (!current.properties.is_empty()).then(|| {
            let key = key.to_string();
            div()
                .id("reset-properties")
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
                .child("Reset Properties")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_override(&key, |o| o.properties.clear());
                    this.commit_playback();
                    cx.notify();
                }))
        });
        Some(div().flex().flex_col().gap_3().child(header).child(body).children(note).children(reset))
    }

    /// One property with the control that suits its kind.
    fn property_row(&self, i: usize, property: &Property, key: &str, current: &WallpaperOverride, cx: &mut Context<Self>) -> Div {
        let label = div().min_w_0().truncate().child(property.label.clone());
        let stored = current.properties.get(&property.key).cloned();
        let default = property.default_text();
        let (wallpaper, name) = (key.to_string(), property.key.clone());
        match &property.kind {
            Kind::Bool { .. } => {
                let on = stored.as_deref().unwrap_or(&default) == "1";
                row_with(label, switch(("property-switch", i), on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_property(&wallpaper, &name, bool_text(!on), &default);
                    this.commit_playback();
                    cx.notify();
                })))
            }
            Kind::Slider { min, max, step, .. } => {
                let (min, max, step) = (*min, *max, *step);
                let value = stored.as_deref().unwrap_or(&default).parse::<f64>().unwrap_or(min).clamp(min, max);
                let steps = (((max - min) / step).round() as usize).clamp(1, 50);
                let fraction = if max > min { ((value - min) / (max - min)) as f32 } else { 0. };
                let (on_set, on_commit) = (cx.entity(), cx.entity());
                let (set_wallpaper, set_name, set_default) = (wallpaper, name, default);
                let control = stepper(
                    "property-slider",
                    i,
                    fraction,
                    104.,
                    steps,
                    move |stop, _, app| {
                        // The stop's position, rounded to the author's step.
                        let raw = min + (max - min) * stop as f64 / steps as f64;
                        let snapped = (min + ((raw - min) / step).round() * step).clamp(min, max);
                        on_set.update(app, |this, cx| {
                            this.set_property(&set_wallpaper, &set_name, number_text(snapped), &set_default);
                            cx.notify();
                        });
                    },
                    move |_, app| {
                        on_commit.update(app, |this, cx| {
                            this.commit_playback();
                            cx.notify();
                        });
                    },
                );
                row_with(
                    label,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(control)
                        .child(div().w(px(44.)).flex_none().text_right().child(number_text(value))),
                )
            }
            Kind::Combo { options, .. } => {
                let chosen = stored.unwrap_or(default);
                let text = options.iter().find(|(_, value)| *value == chosen).map_or(chosen.clone(), |(label, _)| label.clone());
                let open = self.menu == Some(DetailsMenu::Property(i));
                row_with(
                    label,
                    select(("property-select", i), open, div().max_w(px(120.)).truncate().child(text)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.menu = if this.menu == Some(DetailsMenu::Property(i)) { None } else { Some(DetailsMenu::Property(i)) };
                            cx.notify();
                        },
                    )),
                )
            }
        }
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
