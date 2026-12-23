use crate::ui::keyboard::grid_move;
use gpui::{
    ClickEvent, Context, Div, KeyDownEvent, Stateful, Window, div, hsla, prelude::*, px,
    rgb, uniform_list, ScrollStrategy,
};

use crate::{
    app::Shell,
    theme,
    types::Playlist,
    ui::{artwork, button, edit_text, heading, text_field},
};

const PICK: f32 = 120.;
const PICK_GAP: f32 = 12.;
const NAME_MAX: usize = 40;

impl Shell {
    /// A wallpaper tile in the picker. Clicking adds it to or removes it from the draft.
    fn pick_card(&self, index: usize, cursor: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let key = wallpaper.key();
        let selected = self
            .draft
            .as_ref()
            .is_some_and(|draft| draft.playlist.keys.contains(&key));
        div()
            .id(("pick", index))
            .size(px(PICK))
            .flex_none()
            .relative()
            .rounded_lg()
            .overflow_hidden()
            .border_2()
            .border_color(rgb(if selected { theme::fg() } else { theme::bg() }))
            .cursor_pointer()
            .child(artwork(wallpaper, index, self.settings.animate_previews))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .px_2()
                    .py_1()
                    .bg(hsla(0., 0., 0., 0.65))
                    .text_xs()
                    .truncate()
                    .child(wallpaper.title.clone()),
            )
            .children(selected.then(|| {
                div()
                    .absolute()
                    .top_1()
                    .right_1()
                    .size(px(22.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(theme::fg()))
                    .text_color(rgb(theme::bg()))
                    .child("✓")
            }))
            .when(cursor, |tile| tile.border_2().border_color(rgb(theme::fg())))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_pick(&key);
                cx.notify();
            }))
    }

    /// Adds a wallpaper to the playlist being edited, or takes it out.
    fn toggle_pick(&mut self, key: &str) {
        if let Some(draft) = self.draft.as_mut() {
            let keys = &mut draft.playlist.keys;
            match keys.iter().position(|k| k == key) {
                Some(position) => {
                    keys.remove(position);
                }
                None => keys.push(key.to_string()),
            }
        }
    }

    /// The name field: a focusable box that takes typed characters.
    fn name_field(&self, name: &str, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        text_field("playlist-name", &self.name_focus, name, "Playlist name", 280., window).on_key_down(
            cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let Some(draft) = this.draft.as_mut() else { return };
                if edit_text(&mut draft.playlist.name, event, NAME_MAX) {
                    draft.error = None;
                    cx.notify();
                }
            }),
        )
    }

    pub(crate) fn playlist_editor(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(draft) = self.draft.as_ref() else { return div() };
        let playlist = draft.playlist.clone();
        let title = if draft.index.is_some() { "Edit playlist" } else { "New playlist" };
        let error = draft.error;

        let intervals = div().flex().gap_1().children(Playlist::INTERVALS.iter().enumerate().map(
            |(i, &(label, secs))| {
                button(("interval", i), label, playlist.interval_secs == secs).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(draft) = this.draft.as_mut() {
                            draft.playlist.interval_secs = secs;
                        }
                        cx.notify();
                    }),
                )
            },
        ));
        let orders = div().flex().gap_1().children([("Sequential", false), ("Random", true)].iter().enumerate().map(
            |(i, &(label, random))| {
                button(("order", i), label, playlist.random == random).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        if let Some(draft) = this.draft.as_mut() {
                            draft.playlist.random = random;
                        }
                        cx.notify();
                    },
                ))
            },
        ));

        let videos = div().flex().gap_1().children([("Let videos finish", true), ("Switch on time", false)].iter().enumerate().map(
            |(i, &(label, wait))| {
                button(("video-wait", i), label, playlist.wait_for_video == wait).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        if let Some(draft) = this.draft.as_mut() {
                            draft.playlist.wait_for_video = wait;
                        }
                        cx.notify();
                    },
                ))
            },
        ));

        let width = f32::from(window.viewport_size().width) - theme::SIDEBAR_WIDTH - 2. * theme::GAP;
        let columns = (((width + PICK_GAP) / (PICK + PICK_GAP)) as usize).max(1);
        let rows = self.library.len().div_ceil(columns);

        let field = |label: &'static str, control: Div| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_color(rgb(theme::muted())).child(label))
                .child(control)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(theme::GAP))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading(title, "Pick the wallpapers to rotate"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button("cancel-playlist", "Cancel", false).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.draft = None;
                                    cx.notify();
                                },
                            )))
                            .child(button("save-playlist", "Save", true).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.save_draft();
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(field("Name", div().child(self.name_field(&playlist.name, window, cx))))
                    .child(field("Change every", intervals))
                    .child(field("Order", orders))
                    .child(field("When a video is playing", videos)),
            )
            .child(div().text_color(rgb(if error.is_some() { theme::red_text() } else { theme::muted() })).child(
                error.map_or_else(
                    || format!("{} selected", playlist.keys.len()),
                    str::to_string,
                ),
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .track_focus(&self.pick_focus)
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        let key = event.keystroke.key.as_str();
                        let count = this.library.len();
                        if let Some(next) = grid_move(key, this.pick_cursor, columns, count) {
                            this.pick_cursor = next;
                            this.pick_scroll.scroll_to_item(next / columns.max(1), ScrollStrategy::Nearest);
                        } else if (key == "enter" || key == "space")
                            && let Some(wallpaper) = this.library.get(this.pick_cursor)
                        {
                            let chosen = wallpaper.key();
                            this.toggle_pick(&chosen);
                        } else {
                            return;
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(
                        uniform_list(
                            "pick-grid",
                            rows,
                            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                                let cursor = this.pick_focus.is_focused(window).then_some(this.pick_cursor);
                                range
                                    .map(|row| {
                                        let cards: Vec<_> = (row * columns..((row + 1) * columns).min(this.library.len()))
                                            .map(|i| this.pick_card(i, cursor == Some(i), cx))
                                            .collect();
                                        div().flex().gap(px(PICK_GAP)).pb(px(PICK_GAP)).children(cards)
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .track_scroll(&self.pick_scroll)
                        .flex_1(),
                    ),
            )
    }
}
