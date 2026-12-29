use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, Window, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Popup, Screens, Shell},
    system::displays,
    theme,
    types::{Page, Scaling},
    ui::{artwork, button, danger_button, ghost_button, icon, icon_button, menu_panel, page_title, pill, popup_item, tinted_button},
    views::playlist_options::select_box,
};

/// Height of a monitor's preview.
const PREVIEW_H: f32 = 150.;
/// Narrowest monitor card; more columns are used while each stays this wide.
const CARD_MIN: f32 = 300.;

fn panel() -> Div {
    div().flex().flex_col().gap_3().p_4().rounded_xl().bg(rgb(theme::card())).border_1().border_color(rgb(theme::line()))
}

impl Shell {
    /// The scaling of one monitor: "Default" follows the global setting.
    fn monitor_scaling(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let name = self.displays[i].name.clone();
        let chosen = self.settings.monitor_scaling.get(&name).copied();
        let open = self.popup == Some(Popup::MonitorScaling(i));
        let choices: [(&'static str, Option<Scaling>); 4] = [
            ("Default", None),
            (Scaling::Fill.label(), Some(Scaling::Fill)),
            (Scaling::Fit.label(), Some(Scaling::Fit)),
            (Scaling::Stretch.label(), Some(Scaling::Stretch)),
        ];
        let label = chosen.map_or("Default", Scaling::label);
        let select = select_box(("monitor-scaling", i), label.to_string(), 130.).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.popup = if open { None } else { Some(Popup::MonitorScaling(i)) };
                cx.notify();
            },
        ));
        let list = open.then(|| {
            let items: Vec<_> = choices
                .into_iter()
                .enumerate()
                .map(|(k, (label, value))| {
                    let name = name.clone();
                    popup_item(("monitor-scaling-choice", k), chosen == value, div().child(label)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            match value {
                                Some(scaling) => this.settings.monitor_scaling.insert(name.clone(), scaling),
                                None => this.settings.monitor_scaling.remove(&name),
                            };
                            this.popup = None;
                            // Saves, and restarts the renderers that run with a different scaling.
                            this.commit_playback();
                            cx.notify();
                        },
                    ))
                })
                .collect();
            menu_panel("monitor-scaling-list", &self.popup_focus, 130.).children(items)
        });
        div().relative().child(select).children(list.map(|list| deferred(list).with_priority(2)))
    }

    /// One monitor: its preview, where it is, its scaling and what to do with it. Clicking the
    /// preview makes it the target, and with no wallpaper yet opens Installed to pick one.
    fn monitor_card(&self, i: usize, width: f32, cx: &mut Context<Self>) -> Div {
        let display = &self.displays[i];
        let name = display.name.clone();
        let wallpaper = self.wallpaper_on(&name);
        let target = self.target == i;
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
        let preview_name = name.clone();
        let preview = div()
            .id(("monitor", i))
            .keyboard()
            .h(px(PREVIEW_H))
            .w_full()
            .rounded_lg()
            .overflow_hidden()
            .bg(rgb(theme::raised()))
            .cursor_pointer()
            .child(body)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_target(i);
                if wallpaper.is_none() {
                    this.status = format!("Choose a wallpaper for {preview_name}").into();
                    this.page = Page::Installed;
                    this.popup = None;
                }
                cx.notify();
            }));
        let title = wallpaper.map_or_else(|| "No wallpaper".to_string(), |index| self.library[index].title.to_string());
        let detail = format!("{}x{} at {}, {} - {title}", display.width, display.height, display.x, display.y);
        let heading = if display.primary { format!("{name} (primary)") } else { name.clone() };
        let stop_name = name.clone();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(tinted_button(("use-target", i), "check", if target { "Target" } else { "Use as target" }, if target { theme::accent() } else { theme::fg() }).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_target(i);
                    cx.notify();
                }),
            ))
            .child(ghost_button(("choose-wallpaper", i), "images", "Choose wallpaper").on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.set_target(i);
                    this.page = Page::Installed;
                    this.popup = None;
                    cx.notify();
                },
            )))
            .children(wallpaper.is_some().then(|| {
                danger_button(("stop-monitor", i), Some("square"), "Stop").on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.stop_screen(&stop_name);
                        cx.notify();
                    },
                ))
            }));
        panel()
            .w(px(width))
            .flex_none()
            .gap_2()
            .when(target, |card| card.border_color(rgb(theme::accent())))
            .child(preview)
            .child(div().font_weight(FontWeight::BOLD).child(heading))
            .child(div().truncate().text_xs().text_color(rgb(theme::muted())).child(detail))
            .child(div().flex().items_center().justify_between().child("Scaling").child(self.monitor_scaling(i, cx)))
            .child(actions)
    }

    /// What "Apply to displays" applies: the chosen playlist, else the wallpaper selected on
    /// Installed, else the one that is playing.
    fn apply_subject(&self) -> Option<(ApplyTarget, String)> {
        if let Some(index) = self.displays_playlist.filter(|&i| i < self.playlists.len()) {
            return Some((ApplyTarget::Playlist(index), self.playlists[index].name.clone()));
        }
        let index = self.selected.or(self.active)?;
        Some((ApplyTarget::Wallpaper(index), self.library.get(index)?.title.to_string()))
    }

    fn item_select(&self, cx: &mut Context<Self>) -> Div {
        let open = self.popup == Some(Popup::ApplyItem);
        let wallpaper = self
            .selected
            .or(self.active)
            .and_then(|i| self.library.get(i))
            .map_or_else(|| "No wallpaper selected".to_string(), |w| format!("{} (selected wallpaper)", w.title));
        let playlist = self.displays_playlist.filter(|&i| i < self.playlists.len());
        let label = playlist.map_or_else(|| wallpaper.clone(), |i| format!("Playlist: {}", self.playlists[i].name));
        let select = select_box("apply-item", label, 320.).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.popup = if open { None } else { Some(Popup::ApplyItem) };
            cx.notify();
        }));
        let list = open.then(|| {
            let options = std::iter::once((None, wallpaper))
                .chain(self.playlists.iter().enumerate().map(|(i, p)| (Some(i), format!("Playlist: {}", p.name))));
            let items: Vec<_> = options
                .enumerate()
                .map(|(k, (value, label))| {
                    popup_item(("apply-item-choice", k), playlist == value, div().min_w_0().truncate().child(label))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.displays_playlist = value;
                            this.popup = None;
                            cx.notify();
                        }))
                })
                .collect();
            menu_panel("apply-item-list", &self.popup_focus, 320.).children(items)
        });
        div().relative().child(select).children(list.map(|list| deferred(list).with_priority(2)))
    }

    /// "Apply to displays": picks where the Apply buttons go. Click the pick again to undo it.
    fn apply_card(&self, cx: &mut Context<Self>) -> Div {
        let subject = self.apply_subject();
        let chosen = self.chosen_screens();
        let go = |id: (&'static str, usize), icon_name: &'static str, label: String, screens: Screens, cx: &mut Context<Self>| {
            let on = chosen == screens;
            let mode = if on { String::new() } else { self.mode_text(screens) };
            pill(id, icon_name, label, false, on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.apply_mode = mode.clone();
                this.save_settings();
                cx.notify();
            }))
        };
        let mut buttons: Vec<Stateful<Div>> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| go(("apply-one", i), "monitor", format!("Only {}", display.name), Screens::One(i), cx))
            .collect();
        if self.displays.len() >= 2 {
            buttons.push(go(("apply-all", 0), "copy", "Clone to all displays".into(), Screens::All, cx));
            buttons.push(go(("apply-stretch", 0), "layers", "Stretch across all".into(), Screens::Stretched, cx));
            for (g, group) in self.settings.display_groups.iter().enumerate() {
                buttons.push(go(("apply-group", g), "layers", format!("Stretch: {}", group.label()), Screens::Group(g), cx));
            }
        }
        let title = match &subject {
            Some((_, name)) => format!("Apply {name} to displays"),
            None => "Apply to displays".to_string(),
        };
        let apply = subject.map(|(target, _)| {
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(self.apply_button(target, cx))
                .child(ghost_button("apply-startup", "monitor", "Start with this at launch").on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.set_startup_choice(target);
                        cx.notify();
                    },
                )))
        });
        panel()
            .child(div().font_weight(FontWeight::BOLD).child(title))
            .child(div().flex().items_center().gap_3().child("Item").child(self.item_select(cx)))
            .child(div().flex().flex_wrap().items_center().gap_2().children(buttons))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::muted()))
                    .child("The highlighted choice is where every Apply button goes. Press it again to go back to the target."),
            )
            .children(apply)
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
        panel()
            .child(div().font_weight(FontWeight::BOLD).child("Display groups"))
            .child(div().text_color(rgb(theme::muted())).child(
                "Pick two or more monitors and save them as a group. Then use \"Apply to displays\" above to \
                 spread one wallpaper across the group. Needs a Wayland session.",
            ))
            .child(div().flex().flex_wrap().items_center().gap_2().children(picks).child(save))
            .children(saved)
    }

    pub(crate) fn displays_page(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let page = f32::from(window.viewport_size().width) - theme::nav_width() - 2. * theme::PAGE_PAD - 2.;
        let count = self.displays.len().max(1);
        let columns = (((page + theme::GAP) / (CARD_MIN + theme::GAP)) as usize).clamp(1, count.max(2));
        let width = (page - (columns - 1) as f32 * theme::GAP) / columns as f32;
        // Cards follow the monitors from left to right, then top to bottom.
        let mut order: Vec<usize> = (0..self.displays.len()).collect();
        order.sort_by_key(|&i| (self.displays[i].x, self.displays[i].y));
        let cards: Vec<Div> = order.into_iter().map(|i| self.monitor_card(i, width, cx)).collect();

        let notice = (!self.displays_real).then(|| {
            div().text_color(rgb(theme::muted())).child(
                "No monitors detected (needs a Wayland compositor with xdg-output, or an X server with RandR). \
                 Showing a placeholder; Apply is simulated.",
            )
        });
        let session = div()
            .px_2()
            .py_0p5()
            .rounded_full()
            .text_xs()
            .bg(rgb(theme::accent_soft()))
            .text_color(rgb(theme::accent()))
            .child(displays::session_name(self.displays_real));
        let refresh = ghost_button("refresh-displays", "refresh", "Refresh").on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.refresh_displays();
                cx.notify();
            },
        ));

        div()
            .id("displays")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(theme::PAGE_PAD))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().flex().items_center().gap_2().child(page_title("Displays")).child(session))
                    .child(refresh),
            )
            .children(notice)
            .child(div().flex().flex_wrap().flex_none().items_start().gap(px(theme::GAP)).children(cards))
            .child(self.apply_card(cx).flex_none())
            .children((self.displays.len() >= 2).then(|| self.groups_card(cx).flex_none()))
    }
}
