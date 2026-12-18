use gpui::{AnyElement, ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{artwork, button, heading},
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
        let meta = format!(
            "{} wallpapers, every {}, {order}",
            items.len(),
            playlist.interval_label()
        );

        let thumbnails = items.iter().take(8).map(|&i| {
            div()
                .size(px(64.))
                .flex_none()
                .rounded_md()
                .overflow_hidden()
                .child(artwork(&self.library[i], i))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .bg(rgb(theme::CARD))
            .border_1()
            .border_color(rgb(if running { theme::FG } else { theme::LINE }))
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
                            .child(div().text_color(rgb(theme::MUTED)).child(meta)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(("play", index), if running { "Stop" } else { "Play" }, true)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        if running {
                                            this.stop();
                                        } else {
                                            this.start_playlist(index);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(button(("edit", index), "Edit", false).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.edit_playlist(index);
                                    cx.notify();
                                },
                            )))
                            .child(button(("delete", index), "Delete", false).on_click(cx.listener(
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
            .p(px(theme::GAP))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading("Playlists", "Rotate wallpapers on a timer"))
                    .child(button("new-playlist", "New playlist", true).on_click(cx.listener(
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
