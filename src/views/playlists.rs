use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, Stateful, Window, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Shell, Step},
    theme,
    ui::{artwork, ghost_button, page_title, primary_button, tinted_button},
};

/// Side of a wallpaper thumbnail in a playlist card.
const THUMB: f32 = 64.;
/// Thumbnails shown before the rest is summed up as "+N".
const MAX_THUMBS: usize = 24;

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
        let count = items.len();
        let summary = format!(
            "{count} wallpaper{} - every {} - {order}",
            if count == 1 { "" } else { "s" },
            playlist.interval_label()
        );

        let title = div()
            .flex_1()
            .min_w(px(180.))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().min_w_0().truncate().text_base().font_weight(FontWeight::BOLD).child(playlist.name.clone()))
                    .children(running.then(|| {
                        div()
                            .flex_none()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .text_xs()
                            .bg(rgb(theme::accent_soft()))
                            .text_color(rgb(theme::accent()))
                            .child("Playing")
                    })),
            )
            .child(div().text_xs().text_color(rgb(theme::muted())).child(summary));

        let edit = ghost_button(("playlist-edit", index), "pencil", "Edit").on_click(cx.listener(
            move |this, _: &ClickEvent, window, cx| {
                this.delete_armed = None;
                this.edit_playlist(index);
                let focus = this.name_focus.clone();
                window.focus(&focus, cx);
                cx.notify();
            },
        ));
        // Deleting cannot be undone, so it takes two presses.
        let armed = self.delete_armed == Some(index);
        let label = if armed { "Click again to delete" } else { "Delete" };
        let delete = tinted_button(("playlist-delete", index), "trash", label, theme::red_text())
            .when(armed, |button| button.bg(rgb(theme::red_bg())).border_color(rgb(theme::red_border())))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if this.delete_armed == Some(index) {
                    this.delete_playlist(index);
                } else {
                    this.delete_armed = Some(index);
                }
                cx.notify();
            }));

        let step = |id: &'static str, glyph: &'static str, label: &'static str, step: Step, cx: &mut Context<Self>| {
            ghost_button((id, index), glyph, label).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.step_playlist(step, cx);
                cx.notify();
            }))
        };
        let actions = div().flex().flex_wrap().items_center().gap_2();
        let actions = if running {
            actions
                .child(step("playlist-previous", "chevron-left", "Previous", Step::Previous, cx))
                .child(step("playlist-next", "chevron-right", "Next", Step::Next, cx))
                .child(ghost_button(("playlist-stop", index), "square", "Stop").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.stop();
                        cx.notify();
                    },
                )))
        } else {
            actions.child(self.apply_button(ApplyTarget::Playlist(index), cx))
        };

        let thumbs = items.iter().take(MAX_THUMBS).map(|&i| {
            div()
                .size(px(THUMB))
                .flex_none()
                .rounded_lg()
                .overflow_hidden()
                .child(artwork(&self.library[i], i, self.settings.animate_previews))
        });
        let more = (count > MAX_THUMBS).then(|| {
            div()
                .size(px(THUMB))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .bg(rgb(theme::raised()))
                .text_color(rgb(theme::muted()))
                .child(format!("+{}", count - MAX_THUMBS))
        });

        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_3()
            .p_4()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(if running { theme::accent() } else { theme::line() }))
            .child(div().flex().flex_wrap().items_center().gap_2().child(title).child(actions.child(edit).child(delete)))
            .child(div().flex().flex_wrap().gap_2().children(thumbs).children(more))
    }

    fn playlist_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let cards: Vec<Div> = (0..self.playlists.len()).map(|i| self.playlist_card(i, cx)).collect();
        let empty = self.playlists.is_empty().then(|| {
            div()
                .text_color(rgb(theme::muted()))
                .child("No playlists yet. Create one to rotate wallpapers on a timer.")
        });
        let new = primary_button("new-playlist", Some("plus"), "New playlist").on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                this.delete_armed = None;
                this.new_playlist();
                let focus = this.name_focus.clone();
                window.focus(&focus, cx);
                cx.notify();
            },
        ));
        div()
            .id("playlists")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(theme::PAGE_PAD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(page_title("Playlists")))
                    .child(new),
            )
            .children(empty)
            .children(cards)
    }
}
