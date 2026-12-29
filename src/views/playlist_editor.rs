//! The playlist editor page: name and Save on top, then the picker with the chosen
//! wallpapers under it, and the options panel (`playlist_options`) on the right.

use crate::ui::keyboard::{Keyboard as _, grid_move};
use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyDownEvent, ScrollStrategy, Stateful, Window, div, hsla,
    linear_color_stop, linear_gradient, prelude::*, px, rgb, uniform_list,
};

use crate::{
    app::Shell,
    theme,
    types::{Compat, LibrarySort},
    ui::{artwork, edit_text, ghost_button, icon, icon_button, primary_button, search_field, text_field, tooltip},
    views::playlist_options::PANEL_W,
};

/// Smallest card of the picker; the grid adds columns while that many fit.
const MIN_CELL: f32 = 120.;
/// Height of the chip area before it scrolls (two rows).
const CHIPS_HEIGHT: f32 = 68.;
/// Longest playlist name.
const NAME_MAX: usize = 40;

impl Shell {
    /// A wallpaper tile in the picker. Clicking adds it to or removes it from the draft.
    fn pick_card(&self, index: usize, side: f32, cursor: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let key = wallpaper.key();
        let selected = self.draft.as_ref().is_some_and(|draft| draft.playlist.keys.contains(&key));
        let compat = self
            .compat
            .get(&key)
            .map(|record| record.status)
            .filter(|&status| status != Compat::Unknown && self.settings.show_compat_dot);
        div()
            .id(("pick", index))
            .size(px(side))
            .flex_none()
            .relative()
            .rounded_xl()
            .overflow_hidden()
            .border_2()
            .border_color(if cursor {
                rgb(theme::fg()).into()
            } else if selected {
                rgb(theme::accent()).into()
            } else {
                hsla(0., 0., 0., 0.)
            })
            .cursor_pointer()
            .child(artwork(wallpaper, index, self.settings.animate_previews))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .pl_2()
                    .pr(px(if selected { 34. } else { 8. }))
                    .pt_6()
                    .pb_1()
                    .text_xs()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(hsla(0., 0., 0., 0.), 0.),
                        linear_color_stop(hsla(0., 0., 0., 0.85), 1.),
                    ))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .truncate()
                    .child(wallpaper.title.clone()),
            )
            .children(selected.then(|| {
                div()
                    .absolute()
                    .bottom_2()
                    .right_2()
                    .size(px(24.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(theme::accent()))
                    .child(icon("check", 14., theme::accent_fg()))
            }))
            .children(compat.map(|status| {
                div().absolute().top_2().right_2().size(px(9.)).rounded_full().bg(rgb(status.color()))
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_pick(&key, cx);
            }))
    }

    /// Adds a wallpaper to the playlist being edited, or takes it out.
    fn toggle_pick(&mut self, key: &str, cx: &mut Context<Self>) {
        self.edit_draft(
            |draft| {
                let keys = &mut draft.playlist.keys;
                match keys.iter().position(|k| k == key) {
                    Some(position) => {
                        keys.remove(position);
                    }
                    None => keys.push(key.to_string()),
                }
            },
            cx,
        );
    }

    /// The chosen wallpapers in play order, each with a button that removes it.
    fn chips(&self, keys: &[String], cx: &mut Context<Self>) -> Stateful<Div> {
        let chips = keys.iter().enumerate().map(|(i, key)| {
            let title = self
                .library
                .iter()
                .find(|wallpaper| wallpaper.key() == *key)
                .map_or_else(|| format!("{key} (not installed)"), |wallpaper| wallpaper.title.clone());
            let key = key.clone();
            div()
                .flex()
                .items_center()
                .gap_1()
                .pl_3()
                .pr_1()
                .h(px(30.))
                .rounded_full()
                .bg(rgb(theme::raised()))
                .border_1()
                .border_color(rgb(theme::line()))
                .child(div().max_w(px(180.)).truncate().child(title))
                .child(
                    div()
                        .id(("chip-remove", i))
                        .keyboard()
                        .size(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme::card())))
                        .child(icon("x", 12., theme::fg()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.toggle_pick(&key, cx);
                        })),
                )
        });
        div()
            .id("playlist-chips")
            .flex()
            .flex_wrap()
            .flex_none()
            .gap_2()
            .max_h(px(CHIPS_HEIGHT))
            .overflow_y_scroll()
            .children(chips)
    }

    pub(crate) fn playlist_editor(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(draft) = self.draft.as_ref() else { return div().id("playlist-editor") };

        // Hidden wallpapers are only offered when the playlist already has them.
        let offered: Vec<usize> = (0..self.library.len())
            .filter(|&i| {
                let key = self.library[i].key();
                !self.hidden.contains(&key) || draft.playlist.keys.contains(&key)
            })
            .collect();
        let shown = self.arrange(offered, &draft.filters, &draft.query, draft.sort, draft.sort_desc);
        let count = shown.len();

        let page = f32::from(window.viewport_size().width) - theme::nav_width() - 2. * theme::PAGE_PAD;
        // 2 px spare, so rounding never clips the last card.
        let width = page - PANEL_W - theme::GAP - 2.;
        let columns = (((width + theme::GAP) / (MIN_CELL + theme::GAP)) as usize).max(1);
        let side = ((width - (columns - 1) as f32 * theme::GAP) / columns as f32).max(80.);
        let rows = count.div_ceil(columns);

        let cancel = |this: &mut Shell, _: &ClickEvent, _: &mut Window, cx: &mut Context<Shell>| {
            this.draft = None;
            this.popup = None;
            cx.notify();
        };
        // What Back, Cancel, Save and the gaps between them take from the row.
        let name_width = (page - 390.).max(160.);
        let name = text_field("playlist-name", &self.name_focus, &draft.playlist.name, "Playlist name", name_width, window)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.edit_draft(
                    |draft| {
                        edit_text(&mut draft.playlist.name, event, NAME_MAX);
                    },
                    cx,
                );
            }));
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(ghost_button("playlist-back", "arrow-left", "Back").on_click(cx.listener(cancel)))
            .child(name)
            .child(div().flex_1())
            .child(ghost_button("cancel-playlist", "x", "Cancel").on_click(cx.listener(cancel)))
            .child(primary_button("save-playlist", Some("check"), "Save playlist").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.popup = None;
                    this.save_draft();
                    cx.notify();
                },
            )));
        // Adds every wallpaper in view, or removes them when all are in already.
        let shown_keys: Vec<String> = shown.iter().map(|&i| self.library[i].key()).collect();
        let all_picked = !shown_keys.is_empty() && shown_keys.iter().all(|key| draft.playlist.keys.contains(key));
        // A narrow window has room for the icons only.
        let narrow = width < 700.;
        let tool = |id: &'static str, glyph: &'static str, label: &'static str| {
            if narrow {
                icon_button(id, glyph).border_1().border_color(rgb(theme::line())).tooltip(tooltip(label))
            } else {
                ghost_button(id, glyph, label)
            }
        };
        let select_all = tool(
            "pick-all",
            if all_picked { "square-check" } else { "square" },
            if all_picked { "Select none" } else { "Select all" },
        )
        .on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.edit_draft(
                    |draft| {
                        let keys = &mut draft.playlist.keys;
                        if all_picked {
                            keys.retain(|key| !shown_keys.contains(key));
                        } else {
                            let new: Vec<String> = shown_keys.iter().filter(|key| !keys.contains(key)).cloned().collect();
                            keys.extend(new);
                        }
                    },
                    cx,
                );
            },
        ));
        let search = search_field("playlist-search", &self.search_focus, &draft.query, "Search", (width - if narrow { 320. } else { 500. }).clamp(120., 360.), window)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.edit_draft(
                    |draft| {
                        edit_text(&mut draft.query, event, 60);
                    },
                    cx,
                );
                this.pick_cursor = 0;
            }));
        let room = f32::from(window.viewport_size().height) - 170.;
        let filter = self.filter_menu(self.installed_filter_sections(), room.min(420.), cx);
        let sort = self.sort_menu(
            draft.sort.label(),
            if draft.sort_desc { "arrow-down" } else { "arrow-up" },
            LibrarySort::ALL.iter().map(|sort| sort.label()).collect(),
            LibrarySort::ALL.iter().position(|&sort| sort == draft.sort).unwrap_or(0),
            Some(draft.sort_desc),
            |this, i, cx| {
                this.edit_draft(
                    |draft| {
                        draft.sort = LibrarySort::ALL[i];
                        draft.sort_desc = draft.sort.starts_descending();
                    },
                    cx,
                );
            },
            cx,
        );

        let direction = tool("pick-direction", "arrow-up-down", if draft.sort_desc { "Descending" } else { "Ascending" })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.edit_draft(|draft| draft.sort_desc = !draft.sort_desc, cx)));

        let keys_shown = shown.clone();
        let grid = div()
            .flex_1()
            .min_h(px(120.))
            .flex()
            .flex_col()
            .track_focus(&self.pick_focus)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let key = event.keystroke.key.as_str();
                if let Some(next) = grid_move(key, this.pick_cursor, columns, keys_shown.len()) {
                    this.pick_cursor = next;
                    this.pick_scroll.scroll_to_item(next / columns.max(1), ScrollStrategy::Nearest);
                    cx.notify();
                } else if (key == "enter" || key == "space")
                    && let Some(&index) = keys_shown.get(this.pick_cursor)
                {
                    let chosen = this.library[index].key();
                    this.toggle_pick(&chosen, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
            }))
            .child(
                uniform_list(
                    "pick-grid",
                    rows,
                    cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                        let cursor = this.pick_focus.is_focused(window).then(|| this.pick_cursor.min(count.saturating_sub(1)));
                        range
                            .map(|row| {
                                let cards: Vec<_> = shown
                                    .iter()
                                    .skip(row * columns)
                                    .take(columns)
                                    .enumerate()
                                    .map(|(column, &i)| this.pick_card(i, side, cursor == Some(row * columns + column), cx))
                                    .collect();
                                div().h(px(side + theme::GAP)).flex().gap(px(theme::GAP)).children(cards)
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.pick_scroll)
                .flex_1(),
            );

        let selected = format!("Selected, in order ({})", draft.playlist.keys.len());
        let picker = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(search)
                    .child(filter)
                    .child(sort)
                    .child(direction)
                    .child(select_all),
            )
            .child(grid)
            .child(div().flex_none().text_xs().text_color(rgb(theme::muted())).child(selected))
            .child(self.chips(&draft.playlist.keys, cx));

        div()
            .id("playlist-editor")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(theme::PAGE_PAD))
            .child(header)
            .children(draft.error.map(|error| div().text_color(rgb(theme::red_text())).child(error)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(theme::GAP))
                    .child(picker)
                    .child(self.playlist_options(draft, window, cx)),
            )
    }
}
