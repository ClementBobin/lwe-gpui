use crate::ui::keyboard::Keyboard as _;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, IsZero, Pixels, Point, ScrollHandle, Stateful, Window, div, point, prelude::*, px, rgb,
};

use crate::{
    app::{ApplyTarget, Shell, Step},
    theme,
    ui::{artwork, ghost_button, icon, page_title, primary_button, tinted_button},
};

/// Side of a wallpaper tile in a playlist row, and the gap between tiles.
const TILE: f32 = 150.;
const TILE_GAP: f32 = 12.;
/// Padding at both ends of a row, so the first and last tile do not touch the card edge.
const ROW_PAD: f32 = 16.;

/// Whether the row of wallpapers can take this wheel event, so the page must stay where it is.
/// `at` is where the row stood before it; at either end the page scrolls on.
fn row_takes_wheel(at: Pixels, scroll: &ScrollHandle, delta: Point<Pixels>) -> bool {
    // A touchpad swipe that is mostly vertical carries a little sideways noise: leave that to the page.
    if !delta.x.is_zero() && f32::from(delta.y).abs() > f32::from(delta.x).abs() {
        return false;
    }
    let step = f32::from(if delta.x.is_zero() { delta.y } else { delta.x });
    let (at, end) = (f32::from(at), -f32::from(scroll.max_offset().x));
    if step < 0. { at > end + 2. } else { step > 0. && at < -2. }
}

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
            .keyboard()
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
        }
        .child(self.startup_button(ApplyTarget::Playlist(index), cx));

        // How far the row can scroll. The row is as wide as the card, which is the page minus
        // the sidebar, the page padding and the card border.
        let scroll = self.playlist_scroll(index);
        let visible = f32::from(window.viewport_size().width) - theme::nav_width() - 2. * theme::PAGE_PAD - 2.;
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
                .child(artwork(&self.library[i], i, self.settings.animate_previews))
        });
        // The mouse wheel over the row moves it sideways (GPUI turns the vertical wheel into a
        // horizontal scroll on a row that only scrolls horizontally); the arrows page it.
        let (wheel, at) = (scroll.clone(), scroll.offset().x);
        let row = div()
            .id(("playlist-row-wheel", index))
            .on_scroll(move |event, window, cx| {
                if row_takes_wheel(at, &wheel, event.delta.pixel_delta(window.line_height())) {
                    cx.stop_propagation();
                }
            })
            .relative()
            .py_3()
            .child(
                div()
                    .id(("playlist-row", index))
                    .keyboard()
                    .flex()
                    .gap(px(TILE_GAP))
                    .px(px(ROW_PAD))
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .children(tiles),
            )
            .children((position > 1.).then(|| self.row_arrow(index, -1., &scroll, max, visible, cx)))
            .children((position < max - 1.).then(|| self.row_arrow(index, 1., &scroll, max, visible, cx)));

        div()
            .flex()
            .flex_col()
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(if running { theme::accent() } else { theme::line() }))
            .child(div().flex().flex_wrap().items_center().gap_2().px_4().pt_4().pb_1().child(title).child(actions.child(edit).child(delete)))
            .child(row)
    }

    fn playlist_list(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let cards: Vec<Div> = (0..self.playlists.len()).map(|i| self.playlist_card(i, window, cx)).collect();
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
