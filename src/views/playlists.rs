use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, ScrollHandle, Stateful, Window, deferred, div, point, prelude::*,
    px, rgb,
};

use crate::{
<<<<<<< HEAD
    app::{ApplyTarget, Shell},
=======
    app::{ApplyTarget, Popup, Shell},
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
    theme,
    ui::{artwork, danger_button, heading, icon, icon_button, popup_item, primary_button},
};

/// Side of a wallpaper tile in a playlist row, and the gap between tiles.
const TILE: f32 = 150.;
const TILE_GAP: f32 = 12.;
/// Padding at both ends of a row, so the first and last tile do not touch the card edge.
const ROW_PAD: f32 = 16.;

impl Shell {
    /// The list of playlists, or the editor while one is being created or edited.
    pub(crate) fn playlists_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.draft.is_some() {
            self.playlist_editor(window, cx).into_any_element()
        } else {
            self.playlist_list(window, cx).into_any_element()
        }
    }

    /// The scroll position of a playlist's row (created the first time it is needed).
    fn playlist_scroll(&self, index: usize) -> ScrollHandle {
        let mut handles = self.playlist_scrolls.borrow_mut();
        while handles.len() <= index {
            handles.push(ScrollHandle::new());
        }
        handles[index].clone()
    }

    /// A round arrow that pages a playlist row. `towards` is -1 for left and +1 for right.
    fn row_arrow(
        &self,
        index: usize,
        towards: f32,
        scroll: &ScrollHandle,
        max: f32,
        visible: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let scroll = scroll.clone();
        let left = towards < 0.;
        let button = div()
            .id((if left { "playlist-left" } else { "playlist-right" }, index))
            .absolute()
            .top(px(12. + TILE / 2. - 14.))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon(if left { "arrow-left" } else { "arrow-right" }, 14., theme::fg()));
        let button = if left { button.left_2() } else { button.right_2() };
        button.on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            let now = -f32::from(scroll.offset().x);
            // Almost a full page, so the tile at the edge stays visible as a landmark.
            let target = (now + towards * visible * 0.8).clamp(0., max);
            scroll.set_offset(point(px(-target), px(0.)));
            cx.notify();
        }))
    }

    fn playlist_card(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let playlist = &self.playlists[index];
        let items = self.playlist_items(playlist);
        let running = self.running.is_some_and(|run| run.playlist == index);
        let order = if playlist.random { "random" } else { "in order" };
        let stat = |icon_name: &'static str, text: String| {
            div().flex().items_center().gap_1().child(icon(icon_name, 13., theme::muted())).child(text)
        };
        let meta = div()
            .flex()
            .items_center()
            .gap_3()
            .text_xs()
            .text_color(rgb(theme::muted()))
            .child(stat("images", items.len().to_string()))
            .child(stat("clock", playlist.interval_label().to_string()))
            .child(stat("shuffle", order.to_string()));

        // How far the row can scroll. The row is as wide as the card, which is the page minus
        // the sidebar, the page padding and the card border.
        let scroll = self.playlist_scroll(index);
        let visible = f32::from(window.viewport_size().width) - theme::SIDEBAR_WIDTH - 2. * theme::PAGE_PAD - 2.;
        let count = items.len() as f32;
        let content = 2. * ROW_PAD + count * TILE + (count - 1.).max(0.) * TILE_GAP;
        let max = (content - visible).max(0.);
        let position = (-f32::from(scroll.offset().x)).clamp(0., max);

        let tiles = items.iter().map(|&i| {
            div()
                .size(px(TILE))
                .flex_none()
                .rounded_xl()
                .overflow_hidden()
                .border_1()
                .border_color(rgb(theme::line()))
                .child(artwork(&self.library[i], i))
        });
        // The mouse wheel over the row moves it sideways (GPUI turns the vertical wheel into a
        // horizontal scroll on a row that only scrolls horizontally); the arrows page it.
        let row = div()
            .relative()
            .py_3()
            .child(
                div()
                    .id(("playlist-row", index))
                    .flex()
                    .gap(px(TILE_GAP))
                    .px(px(ROW_PAD))
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .children(tiles),
            )
            .children((position > 1.).then(|| self.row_arrow(index, -1., &scroll, max, visible, cx)))
            .children((position < max - 1.).then(|| self.row_arrow(index, 1., &scroll, max, visible, cx)));

        let more_open = self.popup == Some(Popup::Playlist(index));
        let more = div()
            .relative()
            .child(icon_button(("playlist-more", index), "ellipsis-vertical").on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.menu = None;
                    this.popup = if this.popup == Some(Popup::Playlist(index)) { None } else { Some(Popup::Playlist(index)) };
                    cx.notify();
                },
            )))
            .children(more_open.then(|| {
                deferred(
                    div()
                        .id(("playlist-popup", index))
                        .absolute()
                        .top_10()
                        .right_0()
                        .w(px(160.))
                        .occlude()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_1()
                        .rounded_lg()
                        .bg(rgb(theme::card()))
                        .border_1()
                        .border_color(rgb(theme::line()))
                        .child(
                            popup_item(
                                ("playlist-edit", index),
                                false,
                                div().flex().items_center().gap_2().child(icon("pencil", 14., theme::muted())).child("Edit"),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.popup = None;
                                this.edit_playlist(index);
                                let focus = this.name_focus.clone();
                                window.focus(&focus, cx);
                                cx.notify();
                            })),
                        )
                        .child(
                            popup_item(
                                ("playlist-delete", index),
                                false,
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(rgb(theme::red_text()))
                                    .child(icon("trash", 14., theme::red_text()))
                                    .child("Delete"),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.popup = None;
                                this.delete_playlist(index);
                                cx.notify();
                            })),
                        ),
                )
                .with_priority(2)
            }));

        let header = div()
            .flex()
            .justify_between()
            .items_center()
            .px_4()
            .pt_4()
            .pb_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child(playlist.name.clone()))
                    .child(meta),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(if running {
                        danger_button(("play", index), Some("square"), "Stop")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.stop();
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        self.apply_button(ApplyTarget::Playlist(index), cx).into_any_element()
                    })
                    .child(more),
            );

        div()
            .flex()
            .flex_col()
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .bg(rgb(theme::card()))
            .border_1()
<<<<<<< HEAD
            .border_color(rgb(if running { theme::ACCENT } else { theme::LINE }))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_lg().child(playlist.name.clone()))
                            .child(meta),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(if running {
                                danger_button(("play", index), Some("square"), "Stop")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.stop();
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            } else {
                                self.apply_button(ApplyTarget::Playlist(index), cx).into_any_element()
                            })
                            .child(icon_button(("edit", index), "pencil").on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.edit_playlist(index);
                                    cx.notify();
                                },
                            )))
                            .child(icon_button(("delete", index), "trash").on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.delete_playlist(index);
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            .child(div().flex().gap_2().children(thumbnails))
=======
            .border_color(rgb(if running { theme::accent() } else { theme::line() }))
            .child(header)
            .child(div().h(px(1.)).w_full().bg(rgb(theme::line())))
            .child(row)
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
    }

    fn playlist_list(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let cards: Vec<Div> = (0..self.playlists.len()).map(|i| self.playlist_card(i, window, cx)).collect();
        let empty = self.playlists.is_empty().then(|| {
            div()
                .text_color(rgb(theme::muted()))
                .child("No playlists yet. Create one to rotate wallpapers on a timer.")
        });

        div()
            .id("playlists")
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
                    .items_center()
                    .child(heading("Playlists", "Rotate wallpapers on a timer"))
                    .child(primary_button("new-playlist", Some("plus"), "New playlist").on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.new_playlist();
                            let focus = this.name_focus.clone();
                            window.focus(&focus, cx);
                            cx.notify();
                        },
                    ))),
            )
            .children(empty)
            .children(cards)
    }
}
