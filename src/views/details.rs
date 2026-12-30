use crate::ui::keyboard::Keyboard as _;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, KeyDownEvent, PathPromptOptions, Stateful, Window, div, prelude::*,
    point, px, rgb,
};

use crate::{
    views::card,
    system::{steam, workshop},
    app::{ApplyTarget, DetailsMenu, DetailsTab, Shell},
    theme,
    types::{
        Compat, Scaling, WallpaperOverride,
        properties::{Kind, Property, bool_text, color_hex, color_text, number_text, parse_color},
    },
    ui::{artwork, button, close_button, icon, motion, row, row_with, edit_text, stepper, switch, tag_chips, text_field, tooltip},
};

/// A bordered selector button that opens an inline list.
fn select(id: impl Into<ElementId>, open: bool, content: Div) -> Stateful<Div> {
    div()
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
        .child(content)
        .child(icon(if open { "chevron-up" } else { "chevron-down" }, 13., theme::muted()))
}

/// One line of an inline list.
fn option(id: (&'static str, usize), selected: bool, content: Div) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard()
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
    pub(crate) fn details(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let key = wallpaper.key();
        let overrides = self.overrides.get(&key).cloned().unwrap_or_default();
        let meta = self.meta.get(&key);
        let playing_anywhere = self.screens.iter().any(|&(_, w)| w == index);

        let cover = motion::fade(
            card::cover(180., artwork(wallpaper, index, self.settings.animate_previews)),
            ("cover", index),
        );

        // Outside the scrolling part, so it stays put whatever the scroll position.
        let close = close_button("close").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.selected = None;
            this.menu = None;
            this.popup = None;
            this.uninstall_armed = None;
            cx.notify();
        }));

        // What Steam knows about it (rating, author, subscribers), once it has answered.
        let info = self.workshop.installed.get(&key);
        let details = info.and_then(Option::as_ref);
        let rating = details.map(|item| card::rating_row(item.rating).into_any_element());
        let author = match details.filter(|item| !item.creator.is_empty()) {
            Some(item) => self.creator_row(item.creator.clone(), cx).into_any_element(),
            None => div().text_color(rgb(theme::muted())).child(format!("by {}", wallpaper.author)).into_any_element(),
        };
        let title = card::title_block(wallpaper.title.clone(), rating, Some(author));

        // Offline until asked: the panel shows the local files only.
        let loading = matches!(info, Some(None));
        let load_info = (loading || self.can_load_installed_info(&key)).then(|| {
            let id = key.clone();
            let label = if loading { "Loading Steam info..." } else { "Load Steam info" };
            button("load-steam-info", label, false).justify_center().on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| this.load_installed_info(id.clone(), cx),
            ))
        });

        // Placeholder wallpapers have no folder, so they get no Uninstall button.
        let uninstall = wallpaper.dir.is_some().then(|| self.uninstall_button("uninstall", vec![key.clone()], cx).w_full());

        // Apply and Stop.
        let apply_row = div()
            .flex()
            .gap_1()
            .child(self.apply_button(ApplyTarget::Wallpaper(index), cx).flex_1())
            .child(
                div()
                    .id("stop")
                    .keyboard()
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
            );
        let actions = div()
            .flex()
            .flex_col()
            .gap_2()
            .children(uninstall)
            .child(self.icon_actions(index, &key, cx));

        // Type / Resolution / Size.
        let mut kind = wallpaper.kind.clone();
        if let Some(first) = kind.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let resolution = meta
            .and_then(|m| m.resolution)
            .map_or("N/A".to_string(), |(width, height)| format!("{width}x{height}"));
        let facts = card::facts(
            kind,
            resolution,
            details.map(|item| item.subscribers),
            meta.map_or(0, |m| m.size_bytes),
        );

        // Tags as chips.
        let tags_block =
            tag_chips(wallpaper.tags.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect());

        let header = vec![
            cover,
            title.into_any_element(),
            apply_row.into_any_element(),
            self.details_tabs(cx).into_any_element(),
        ];
        let mut content: Vec<AnyElement> = Vec::new();
        match self.details_tab {
            DetailsTab::Info => {
                content.extend(load_info.map(IntoElement::into_any_element));
                content.extend(self.steam_line().map(IntoElement::into_any_element));
                content.push(facts.into_any_element());
                content.extend(tags_block.map(IntoElement::into_any_element));
                content.extend(details.and_then(|item| card::description(&item.description)).map(IntoElement::into_any_element));
                content.push(card::divider().into_any_element());
                content.push(self.compat_block(&key, cx).into_any_element());
                content.push(card::divider().into_any_element());
                content.push(actions.into_any_element());
            }
            DetailsTab::Settings => content.push(self.wallpaper_settings(index, &key, &overrides, cx).into_any_element()),
            DetailsTab::Properties => content.push(match self.properties_block(&key, &overrides, window, cx) {
                Some(block) => block.into_any_element(),
                None => div()
                    .text_color(rgb(theme::muted()))
                    .child("This wallpaper has nothing to adjust.")
                    .into_any_element(),
            }),
        }
        card::panel("details-panel", header, content, close, &self.details_focus, &self.details_scroll)
    }

    /// Hide, Open in Steam, Open folder and Apply at startup: icons in one row, named by tooltips.
    /// One that does not apply to this wallpaper is dimmed, so the others keep their place.
    fn icon_actions(&self, index: usize, key: &str, cx: &mut Context<Self>) -> Div {
        let plain = |id: &'static str, icon_name: &'static str, tip: &'static str| {
            div()
                .id(id)
                .keyboard()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .h(px(32.))
                .rounded_lg()
                .border_1()
                .border_color(rgb(theme::line()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon(icon_name, 16., theme::fg()))
                .tooltip(tooltip(tip))
        };
        let off = |id: &'static str, icon_name: &'static str, tip: &'static str| {
            plain(id, icon_name, tip).opacity(0.35).cursor_default()
        };

        // Hide (or show again): the wallpaper leaves the grid and the random picks, nothing is deleted.
        let is_hidden = self.hidden.contains(key);
        let hide = plain(
            "hide",
            if is_hidden { "eye" } else { "eye-off" },
            if is_hidden { "Show again" } else { "Hide from the library" },
        )
        .on_click(cx.listener({
            let key = key.to_string();
            move |this, _: &ClickEvent, _, cx| {
                this.set_hidden_for(vec![key.clone()], !is_hidden);
                cx.notify();
            }
        }));

        let in_steam = if steam::is_item_id(key) {
            let id = key.to_string();
            plain("open-in-steam", "external-link", "Open in Steam").on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.steam_note = match workshop::open_in_steam(&id) {
                        Ok(()) => "Opened in Steam.".to_string(),
                        Err(error) => error,
                    };
                    cx.notify();
                },
            ))
        } else {
            off("open-in-steam", "external-link", "Not a Steam Workshop wallpaper")
        };

        let folder = match self.library[index].dir.clone() {
            Some(dir) => plain("open-folder", "folder", "Open folder").on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    if let Err(error) = workshop::open_folder(&dir) {
                        this.steam_note = error;
                    }
                    cx.notify();
                },
            )),
            None => off("open-folder", "folder", "This wallpaper has no folder"),
        };

        let at_start = self.startup_button(ApplyTarget::Wallpaper(index), cx).flex_1();

        div().flex().gap_2().child(hide).child(in_steam).child(folder).child(at_start)
    }

    /// Info, Settings and Properties, with a line that slides under the open one.
    fn details_tabs(&self, cx: &mut Context<Self>) -> Div {
        let width = (theme::details_width() - 33.) / 3.;
        let at = |tab: DetailsTab| DetailsTab::ALL.iter().position(|&t| t == tab).unwrap_or(0) as f32 * width;
        let line = div().absolute().bottom_0().w(px(width)).h(px(2.)).bg(rgb(theme::accent()));
        div()
            .relative()
            .flex()
            .border_b_1()
            .border_color(rgb(theme::line()))
            .children(DetailsTab::ALL.iter().enumerate().map(|(i, &tab)| {
                let on = self.details_tab == tab;
                let label = match tab {
                    DetailsTab::Info => "Info",
                    DetailsTab::Settings => "Settings",
                    DetailsTab::Properties => "Properties",
                };
                div()
                    .id(("details-tab", i))
                    .keyboard()
                    .w(px(width))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(rgb(if on { theme::fg() } else { theme::muted() }))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if this.details_tab != tab {
                            this.tab_from = this.details_tab;
                            this.details_tab = tab;
                            this.menu = None;
                            this.details_scroll.set_offset(point(px(0.), px(0.)));
                            cx.notify();
                        }
                    }))
            }))
            .child(motion::glide(
                line,
                ("tab-line", self.details_tab as usize),
                at(self.tab_from),
                at(self.details_tab),
                |line, x| line.left(px(x)),
            ))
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

    /// The "Properties" tab: what the wallpaper's author made adjustable. Each
    /// change is stored in this wallpaper's overrides and passed with `--set-property`.
    fn properties_block(
        &self,
        key: &str,
        current: &WallpaperOverride,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let found = self.properties.get(key)?;
        if found.items.is_empty() {
            return None;
        }
        let mut body = div().flex().flex_col().gap_3();
        for (i, property) in found.items.iter().enumerate() {
            if !found.visible(property, &current.properties) {
                continue;
            }
            if let Some(heading) = &property.heading {
                body = body.child(div().text_xs().font_weight(FontWeight::BOLD).child(heading.clone()));
            }
            body = body.child(self.property_row(i, property, key, current, cx));
            if self.menu == Some(DetailsMenu::Property(i)) {
                body = body.children(self.property_editor(property, key, current, window, cx));
            }
        }
        let reset = (!current.properties.is_empty()).then(|| {
            let key = key.to_string();
            div()
                .id("reset-properties")
                .keyboard()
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
        Some(div().flex().flex_col().gap_3().child(body).children(reset))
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
            Kind::Color { .. } => {
                let value = stored.unwrap_or(default);
                let shown = parse_color(&value).map_or(0, |(channels, _)| color_hex(channels));
                let open = self.menu == Some(DetailsMenu::Property(i));
                let swatch = div().w(px(36.)).h(px(16.)).rounded_sm().bg(rgb(shown));
                row_with(
                    label,
                    select(("property-color", i), open, swatch).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_property_editor(i, value.clone());
                        cx.notify();
                    })),
                )
            }
            Kind::Text { .. } | Kind::Path { .. } => {
                let value = stored.unwrap_or(default);
                let text = if value.is_empty() { "Not set".to_string() } else { value.clone() };
                let open = self.menu == Some(DetailsMenu::Property(i));
                row_with(
                    label,
                    select(("property-text", i), open, div().max_w(px(120.)).truncate().child(text)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.toggle_property_editor(i, value.clone());
                            cx.notify();
                        },
                    )),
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

    /// Opens or closes the editor under a property, starting from its current value.
    fn toggle_property_editor(&mut self, i: usize, value: String) {
        let open = self.menu == Some(DetailsMenu::Property(i));
        self.menu = (!open).then_some(DetailsMenu::Property(i));
        // Colors are typed as hex.
        self.property_draft = match parse_color(&value) {
            Some((channels, _)) if value.contains(' ') => format!("#{:06x}", color_hex(channels)),
            _ => value,
        };
    }

    /// Stores a value and restarts the renderer so it shows.
    fn apply_property(&mut self, key: &str, name: &str, value: String, default: &str, cx: &mut Context<Self>) {
        self.set_property(key, name, value, default);
        self.commit_playback();
        cx.notify();
    }

    /// What opens under a combo, color, text or path property.
    fn property_editor(
        &self,
        property: &Property,
        key: &str,
        current: &WallpaperOverride,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let value = current.properties.get(&property.key).cloned().unwrap_or_else(|| property.default_text());
        let panel = div().flex().flex_col().gap_2().p_2().rounded_lg().bg(rgb(theme::bg())).border_1().border_color(rgb(theme::line()));
        let target = || (key.to_string(), property.key.clone(), property.default_text());
        match &property.kind {
            Kind::Bool { .. } | Kind::Slider { .. } => None,
            Kind::Combo { options, .. } => Some(panel.gap_0().children(options.iter().enumerate().map(|(j, (label, choice))| {
                let (wallpaper, name, default) = target();
                let choice_value = choice.clone();
                option(("property-option", j), *choice == value, div().child(label.clone())).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.menu = None;
                        this.apply_property(&wallpaper, &name, choice_value.clone(), &default, cx);
                    },
                ))
            }))),
            Kind::Color { default, alpha } => {
                let alpha = *alpha;
                let rgb_now = parse_color(&value).map_or(*default, |(channels, _)| channels);
                const PRESETS: [u32; 8] = [0xffffff, 0x000000, 0xef4444, 0xf97316, 0xeab308, 0x22c55e, 0x3b82f6, 0xa855f7];
                let presets = div().flex().justify_between().children(PRESETS.iter().enumerate().map(|(j, &hex)| {
                    let (wallpaper, name, default) = target();
                    let channels = [16, 8, 0].map(|shift| f64::from((hex >> shift) & 0xff) / 255.);
                    div()
                        .id(("property-preset", j))
                        .keyboard_outline()
                        .size(px(20.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(theme::line()))
                        .bg(rgb(hex))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.property_draft = format!("#{hex:06x}");
                            this.apply_property(&wallpaper, &name, color_text(channels, alpha), &default, cx);
                        }))
                }));
                let channels = [("property-red", "R"), ("property-green", "G"), ("property-blue", "B")]
                    .into_iter()
                    .enumerate()
                    .map(|(channel, (id, label))| {
                        let (wallpaper, name, default) = target();
                        let (on_set, on_commit) = (cx.entity(), cx.entity());
                        // 51 stops of 5 on the 0-255 scale.
                        let control = stepper(
                            id,
                            0,
                            rgb_now[channel] as f32,
                            180.,
                            51,
                            move |stop, _, app| {
                                let mut next = rgb_now;
                                next[channel] = stop as f64 / 51.;
                                on_set.update(app, |this, cx| {
                                    this.property_draft = format!("#{:06x}", color_hex(next));
                                    this.set_property(&wallpaper, &name, color_text(next, alpha), &default);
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
                        row_with(div().child(label), control)
                    })
                    .collect::<Vec<_>>();
                let hex = self.property_input(property, key, "#rrggbb", window, cx);
                Some(panel.child(presets).children(channels).child(hex))
            }
            Kind::Text { .. } => Some(panel.child(self.property_input(property, key, "Type, then press Enter", window, cx))),
            Kind::Path { directory, .. } => {
                let directory = *directory;
                let (wallpaper, name, default) = target();
                let browse = select("property-browse", false, div().child("Browse...")).on_click(cx.listener(
                    move |_, _: &ClickEvent, _, cx| {
                        let chosen = cx.prompt_for_paths(PathPromptOptions {
                            files: !directory,
                            directories: directory,
                            multiple: false,
                            prompt: None,
                        });
                        let (wallpaper, name, default) = (wallpaper.clone(), name.clone(), default.clone());
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(paths))) = chosen.await
                                && let Some(path) = paths.first()
                            {
                                let path = path.to_string_lossy().into_owned();
                                let _ = this.update(cx, |this, cx| {
                                    this.property_draft = path.clone();
                                    this.apply_property(&wallpaper, &name, path, &default, cx);
                                });
                            }
                        })
                        .detach();
                    },
                ));
                let input = self.property_input(property, key, "Path, then press Enter", window, cx);
                Some(panel.child(input).child(browse))
            }
        }
    }

    /// The typed box of a color, text or path property. Enter applies it, Ctrl+V pastes.
    fn property_input(
        &self,
        property: &Property,
        key: &str,
        placeholder: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (wallpaper, name, default) = (key.to_string(), property.key.clone(), property.default_text());
        let color = match property.kind {
            Kind::Color { alpha, .. } => Some(alpha),
            _ => None,
        };
        let width = theme::details_width() - 56.;
        text_field("property-input", &self.property_focus, &self.property_draft, placeholder, width, window)
            .overflow_hidden()
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                if stroke.key == "enter" {
                    let typed = this.property_draft.clone();
                    let value = match color {
                        // Anything that is not a color is left in the box to be fixed.
                        Some(alpha) => match parse_color(&typed) {
                            Some((channels, own)) => color_text(channels, own.or(alpha)),
                            None => return,
                        },
                        None => typed,
                    };
                    this.apply_property(&wallpaper, &name, value, &default, cx);
                } else if stroke.key == "v" && (stroke.modifiers.control || stroke.modifiers.platform) {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        this.property_draft.extend(text.chars().filter(|c| !c.is_control()));
                        cx.notify();
                    }
                } else if edit_text(&mut this.property_draft, event, 4096) {
                    cx.notify();
                }
            }))
    }

    /// The "Settings" tab: this wallpaper's overrides of the global settings.
    fn wallpaper_settings(&self, index: usize, key: &str, current: &WallpaperOverride, cx: &mut Context<Self>) -> Div {
        let global = &self.settings;
        let scaling = current.scaling.unwrap_or(global.scaling);
        let volume = current.volume.unwrap_or(global.volume);
        let muted = current.muted.unwrap_or(global.mute_audio);
        let reactive = current.reactive.unwrap_or(global.audio_reactive);
        let no_mouse = current.disable_mouse.unwrap_or(global.disable_mouse);
        let no_parallax = current.disable_parallax.unwrap_or(global.disable_parallax);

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
                .keyboard()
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
