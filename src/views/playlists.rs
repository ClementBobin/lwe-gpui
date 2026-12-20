use gpui::{AnyElement, ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{artwork, danger_button, heading, icon, icon_button, primary_button},
};

impl Shell {
    /// The list of playlists, or the editor while one is being created or edited.
    pub(crate) fn playlists_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.draft.is_some() {
            self.playlist_editor(window, cx).into_any_element()
        } else {
            self.playlist_list(cx).into_any_element()
        }
    }

    fn playlist_card(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let playlist = &self.playlists[index];
        let items = self.playlist_items(playlist);
        let running = self.running.is_some_and(|run| run.playlist == index);
        let order = if playlist.random { "random" } else { "in order" };
        let meta = div()
            .flex()
            .items_center()
            .gap_3()
            .text_color(rgb(theme::MUTED))
            .child(div().flex().items_center().gap_1().child(icon("images", 13., theme::MUTED)).child(items.len().to_string()))
            .child(div().flex().items_center().gap_1().child(icon("clock", 13., theme::MUTED)).child(playlist.interval_label()))
            .child(div().flex().items_center().gap_1().child(icon("shuffle", 13., theme::MUTED)).child(order));

        let thumbnails = items.iter().take(8).map(|&i| {
            div()
                .size(px(120.))
                .flex_none()
                .rounded_lg()
                .overflow_hidden()
                .child(artwork(&self.library[i], i))
        });

        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_3()
            .p_4()
            .rounded_xl()
            .bg(rgb(theme::CARD))
            .border_1()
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
                            .child(
                                if running {
                                    danger_button(("play", index), Some("square"), "Stop")
                                } else {
                                    primary_button(("play", index), Some("monitor"), "Apply")
                                }
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    if running {
                                        this.stop();
                                    } else {
                                        this.start_playlist(index);
                                    }
                                    cx.notify();
                                })),
                            )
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
    }

    fn playlist_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let cards: Vec<Div> = (0..self.playlists.len()).map(|i| self.playlist_card(i, cx)).collect();
        let empty = self.playlists.is_empty().then(|| {
            div()
                .text_color(rgb(theme::MUTED))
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
