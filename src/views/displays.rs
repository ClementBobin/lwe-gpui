use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, div, hsla, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Screens, Shell},
    system::displays,
    theme,
    types::{Page, Scaling},
    ui::{artwork, button, danger_button, ghost_button, heading, icon, icon_button, pill},
};

const MAP_WIDTH: f32 = 640.;
const MAP_HEIGHT: f32 = 190.;
/// Space left between neighbouring monitors in the layout, so each one reads as its own tile.
const TILE_GAP: f32 = 12.;

impl Shell {
    /// The monitor layout, drawn to scale. A monitor with no wallpaper shows a "+": clicking it
    /// makes that monitor the target and opens Installed to pick one. Clicking one that already
    /// has a wallpaper only makes it the target.
    fn monitor_map(&self, cx: &mut Context<Self>) -> Div {
        let min_x = self.displays.iter().map(|d| d.x).min().unwrap_or(0);
        let min_y = self.displays.iter().map(|d| d.y).min().unwrap_or(0);
        let max_x = self.displays.iter().map(|d| d.x + d.width as i32).max().unwrap_or(1);
        let max_y = self.displays.iter().map(|d| d.y + d.height as i32).max().unwrap_or(1);
        let total_w = ((max_x - min_x) as f32).max(1.);
        let total_h = ((max_y - min_y) as f32).max(1.);
        let scale = (MAP_WIDTH / total_w).min(MAP_HEIGHT / total_h);

        let monitors: Vec<Stateful<Div>> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| {
                let wallpaper = self.wallpaper_on(&display.name);
                let body = match wallpaper {
                    Some(index) => artwork(&self.library[index], index, self.settings.animate_previews),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("plus", 22., theme::muted()))
                        .into_any_element(),
                };
                let name = display.name.clone();
                div()
                    .id(("monitor", i))
                    .keyboard()
                    .absolute()
                    .left(px((display.x - min_x) as f32 * scale + TILE_GAP / 2.))
                    .top(px((display.y - min_y) as f32 * scale + TILE_GAP / 2.))
                    .w(px((display.width as f32 * scale - TILE_GAP).max(40.)))
                    .h(px((display.height as f32 * scale - TILE_GAP).max(30.)))
                    .rounded_lg()
                    .overflow_hidden()
                    .border_2()
                    .border_color(rgb(if self.target == i { theme::fg() } else { theme::line() }))
                    .bg(rgb(theme::card()))
                    .cursor_pointer()
                    .child(body)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .rounded_br_md()
                            .bg(hsla(0., 0., 0., if wallpaper.is_some() { 0.65 } else { 0. }))
                            .text_color(rgb(if wallpaper.is_some() { 0xffffff } else { theme::fg() }))
                            .child(display.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_target(i);
                        if wallpaper.is_none() {
                            this.status = format!("Choose a wallpaper for {name}").into();
                            this.page = Page::Installed;
                            this.popup = None;
                        }
                        cx.notify();
                    }))
            })
            .collect();

        div().relative().w(px(total_w * scale)).h(px(total_h * scale)).children(monitors)
    }

    /// The details under a monitor's row: its own scaling, its position, and what to do with it.
    fn display_details(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let display = &self.displays[i];
        let name = display.name.clone();
        let chosen = self.settings.monitor_scaling.get(&name).copied();
        let mut choices: Vec<(&'static str, Option<Scaling>)> = vec![("Default", None)];
        choices.extend(
            [Scaling::Fill, Scaling::Fit, Scaling::Stretch].into_iter().map(|scaling| (scaling.label(), Some(scaling))),
        );

        let scaling = div().flex().gap_1().children(choices.into_iter().enumerate().map(|(k, (label, value))| {
            let name = name.clone();
            button(("monitor-scaling", i * 10 + k), label, chosen == value).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    match value {
                        Some(scaling) => this.settings.monitor_scaling.insert(name.clone(), scaling),
                        None => this.settings.monitor_scaling.remove(&name),
                    };
                    // Saves, and restarts the renderers that run with a different scaling.
                    this.commit_playback();
                    cx.notify();
                },
            ))
        }));

        let stop_name = name.clone();
        let has_wallpaper = self.wallpaper_on(&name).is_some();
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(button(("use-target", i), if self.target == i { "Target" } else { "Use as target" }, self.target == i).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_target(i);
                    cx.notify();
                }),
            ))
            .child(ghost_button(("choose-wallpaper", i), "images", "Choose wallpaper").on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.set_target(i);
                    this.page = Page::Installed;
                    cx.notify();
                },
            )))
            .children(has_wallpaper.then(|| {
                danger_button(("stop-monitor", i), Some("square"), "Stop").on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.stop_screen(&stop_name);
                        cx.notify();
                    },
                ))
            }));

        let line = |label: &'static str, value: Div| {
            div().flex().items_center().justify_between().gap_3().child(div().text_color(rgb(theme::muted())).child(label)).child(value)
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(theme::line()))
            .child(line("Scaling", scaling))
            .child(line(
                "Position",
                div().child(format!(
                    "{}, {}{}",
                    display.x,
                    display.y,
                    if display.primary { "  (primary)" } else { "" }
                )),
            ))
            .child(actions)
    }

    /// What the "Apply to displays" card applies: a chosen playlist, else the wallpaper that is
    /// selected on the Installed page, else the one the target monitor shows.
    fn apply_subject(&self) -> Option<(ApplyTarget, String)> {
        if let Some(index) = self.displays_playlist.filter(|&i| i < self.playlists.len()) {
            return Some((ApplyTarget::Playlist(index), format!("Playlist {}", self.playlists[index].name)));
        }
        let index = self.selected.or(self.active)?;
        Some((ApplyTarget::Wallpaper(index), self.library.get(index)?.title.clone()))
    }

    /// "Apply to displays": the ways to apply that the Apply button of a wallpaper leaves out.
    fn apply_card(&self, cx: &mut Context<Self>) -> Div {
        let subject = self.apply_subject();
        let playlists = self.playlists.iter().enumerate().map(|(i, playlist)| {
            let on = self.displays_playlist == Some(i);
            pill(("apply-playlist", i), "list", playlist.name.clone(), false, on).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.displays_playlist = if on { None } else { Some(i) };
                    cx.notify();
                },
            ))
        });
        let mut card = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .child(div().font_weight(FontWeight::BOLD).child("Apply to displays"))
            .child(div().text_color(rgb(theme::muted())).child(match &subject {
                Some((_, name)) => format!("Applies: {name}. Select another wallpaper in Installed, or pick a playlist below."),
                None => "Select a wallpaper in Installed first, or pick a playlist below.".to_string(),
            }));
        if !self.playlists.is_empty() {
            card = card.child(div().flex().flex_wrap().items_center().gap_2().children(playlists));
        }
        let Some((target, _)) = subject else { return card };
        let is_wallpaper = matches!(target, ApplyTarget::Wallpaper(_));
        let go = move |id: (&'static str, usize), icon_name: &'static str, label: String, screens: Screens, cx: &mut Context<Self>| {
            pill(id, icon_name, label, false, false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, screens);
                cx.notify();
            }))
        };
        // One monitor each, then every monitor with its own copy (clone).
        let mut buttons: Vec<Stateful<Div>> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| go(("apply-one", i), "monitor", format!("Only {}", display.name), Screens::One(i), cx))
            .collect();
        if self.displays.len() >= 2 {
            buttons.push(go(("apply-all", 0), "copy", "Clone to all displays".into(), Screens::All, cx));
            if is_wallpaper {
                buttons.push(go(("apply-stretch", 0), "layers", "Stretch across all".into(), Screens::Stretched, cx));
                for (g, group) in self.settings.display_groups.iter().enumerate() {
                    buttons.push(go(("apply-group", g), "layers", format!("Stretch: {}", group.label()), Screens::Group(g), cx));
                }
            }
        }
        let startup = pill("apply-startup", "power", "Start with this at launch", false, false).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.set_startup_choice(target);
                cx.notify();
            },
        ));
        card.child(div().flex().flex_wrap().items_center().gap_2().children(buttons))
            .child(div().flex().items_center().gap_2().child(startup))
    }

    /// "Display groups": pick monitors, save them, then stretch one wallpaper across them from
    /// "Apply to displays".
    fn groups_card(&self, cx: &mut Context<Self>) -> Div {
        let picks = self.displays.iter().enumerate().map(|(i, display)| {
            let name = display.name.clone();
            let on = self.group_draft.contains(&name);
            pill(("group-pick", i), "monitor", name.clone(), false, on).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    if on {
                        this.group_draft.retain(|picked| *picked != name);
                    } else {
                        this.group_draft.push(name.clone());
                    }
                    cx.notify();
                },
            ))
        });
        let can_save = self.group_draft.len() >= 2;
        let save = button("save-group", "Save group", can_save).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.save_group();
            cx.notify();
        }));
        let saved = self.settings.display_groups.iter().enumerate().map(|(g, group)| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child(group.label()))
                .child(icon_button(("delete-group", g), "trash").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if g < this.settings.display_groups.len() {
                        this.settings.display_groups.remove(g);
                        this.save_settings();
                    }
                    cx.notify();
                })))
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .child(div().font_weight(FontWeight::BOLD).child("Display groups"))
            .child(div().text_color(rgb(theme::muted())).child(
                "Pick two or more monitors and save them as a group. Then use \"Apply to displays\" above to \
                 spread one wallpaper across the group. Needs a Wayland session.",
            ))
            .child(div().flex().flex_wrap().items_center().gap_2().children(picks).child(save))
            .children(saved)
    }

    /// Where each RGB device sits; a click moves it to the next place.
    fn led_places_card(&self, cx: &mut Context<Self>) -> Div {
        let names = self.leds.as_ref().map(|leds| leds.devices()).unwrap_or_default();
        let line = |label: String| div().flex().items_center().justify_between().gap_3().child(label);
        let pattern = self.settings.led_pattern;
        let mut card = div().flex().flex_col().gap_2().p_4().rounded_lg().bg(rgb(theme::card()))
            .child("LED placement")
            .child(line(format!("Keyboard: {}", pattern.label())).child(ghost_button("led-pattern", "refresh", "Change").on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.led_pattern = pattern.next();
                    this.save_settings();
                    this.resend_leds();
                    cx.notify();
                }),
            )));
        if names.is_empty() {
            card = card.child(div().text_xs().text_color(rgb(theme::muted())).child("Turn Ambilight on to list devices, then reopen this page."));
        }
        for (i, name) in names.into_iter().enumerate() {
            let place = self.settings.led_places.get(&name).copied().unwrap_or_default();
            card = card.child(line(format!("{name}: {}", place.label())).child(ghost_button(("led-place", i), "monitor", "Move").on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.settings.led_places.insert(name.clone(), place.next());
                    this.save_settings();
                    this.resend_leds();
                    cx.notify();
                }),
            )));
        }
        card
    }

    pub(crate) fn displays_page(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows: Vec<Div> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| {
                let open = self.display_open == Some(i);
                let running = match self.wallpaper_on(&display.name) {
                    Some(wallpaper) => self.library[wallpaper].title.clone(),
                    None => "No wallpaper".to_string(),
                };
                let scaling = self
                    .settings
                    .monitor_scaling
                    .get(&display.name)
                    .map_or("default".to_string(), |scaling| scaling.label().to_lowercase());
                let head = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .size(px(36.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_lg()
                            .bg(rgb(theme::raised()))
                            .child(icon("monitor", 16., theme::muted())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::BOLD).child(display.name.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::muted()))
                                    .child(format!("{} - {}x{}", display.name, display.width, display.height)),
                            ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(div().max_w(px(260.)).truncate().font_weight(FontWeight::BOLD).child(running))
                            .child(div().text_xs().text_color(rgb(theme::muted())).child(format!("Scaling: {scaling}"))),
                    )
                    .child(
                        div()
                            .id(("display-info", i))
                            .keyboard()
                            .size(px(28.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgb(if open { theme::raised() } else { theme::card() }))
                            .hover(|style| style.bg(rgb(theme::raised())))
                            .child(icon("info", 15., theme::muted()))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.display_open = if this.display_open == Some(i) { None } else { Some(i) };
                                cx.notify();
                            })),
                    );
                div()
                    .flex()
                    .flex_col()
                    .rounded_xl()
                    .overflow_hidden()
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .child(head)
                    .children(open.then(|| self.display_details(i, cx)))
            })
            .collect();

        let notice = (!self.displays_real).then(|| {
            div().text_color(rgb(theme::muted())).child(
                "No monitors detected (needs a Wayland compositor with xdg-output, or an X server with RandR). \
                 Showing a placeholder; Apply is simulated.",
            )
        });

        let layout = div()
            .flex()
            .flex_col()
            .rounded_xl()
            .overflow_hidden()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .child(div().px_4().pt_3().text_color(rgb(theme::muted())).child("Monitor Layout"))
            .child(div().flex().justify_center().px_4().py_8().child(self.monitor_map(cx)));

        div()
            .id("displays")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p(px(theme::PAGE_PAD))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_start()
                    .gap_3()
                    .child(heading("Displays", "View wallpapers for each monitor"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .text_xs()
                                    .bg(rgb(theme::raised()))
                                    .text_color(rgb(theme::muted()))
                                    .child(displays::session_name(self.displays_real)),
                            )
                            .child(ghost_button("refresh-displays", "refresh", "Refresh").on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.refresh_displays();
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            .children(notice)
            .child(layout)
            .child(self.apply_card(cx))
            .children((self.displays.len() >= 2).then(|| self.groups_card(cx)))
            .child(self.led_places_card(cx))
            .child(div().text_lg().font_weight(FontWeight::BOLD).child("Display Settings"))
            .children(rows)
    }
}
