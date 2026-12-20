use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyDownEvent, Stateful, Window, div, hsla, linear_color_stop,
    linear_gradient, prelude::*, px, rgb, uniform_list,
};

use crate::{
    app::Shell,
    theme,
    types::{Compat, KindFilter},
    ui::{artwork, edit_text, ghost_button, heading, icon, pill, search_field},
};

impl Shell {
    /// One square wallpaper tile in the grid, `side` px wide.
    fn card(&self, index: usize, side: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let selected = self.selected == Some(index);
        let playing = self.screens.iter().any(|&(_, wallpaper)| wallpaper == index);
        let compat = self
            .compat
            .get(&wallpaper.key())
            .map(|record| record.status)
            .filter(|&status| status != Compat::Unknown && self.settings.show_compat_dot);
        div()
            .id(("card", index))
            .size(px(side))
            .flex_none()
            .relative()
            .rounded_xl()
            .overflow_hidden()
            .border_2()
            .border_color(if selected { rgb(theme::ACCENT).into() } else { hsla(0., 0., 0., 0.) })
            .cursor_pointer()
            .child(artwork(wallpaper, index))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .px_3()
                    .pt_8()
                    .pb_2()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(hsla(0., 0., 0., 0.), 0.),
                        linear_color_stop(hsla(0., 0., 0., 0.85), 1.),
                    ))
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(wallpaper.title.clone()),
            )
            // Top left: this wallpaper is playing on a monitor.
            .children(playing.then(|| {
                div()
                    .absolute()
                    .top_2()
                    .left_2()
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(theme::ACCENT))
                    .child(icon("play", 10., theme::ACCENT_FG))
            }))
            // Top right: how well it runs (only once it is known).
            .children(compat.map(|status| {
                div()
                    .absolute()
                    .top_2()
                    .right_2()
                    .size(px(9.))
                    .rounded_full()
                    .bg(rgb(status.color()))
                    .border_1()
                    .border_color(hsla(0., 0., 0., 0.5))
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.select(index);
                cx.notify();
            }))
    }

    /// Library positions that pass the type filter and the search, in the chosen order.
    fn shown_wallpapers(&self) -> Vec<usize> {
        let query = self.library_query.trim().to_lowercase();
        let mut shown: Vec<usize> = (0..self.library.len())
            .filter(|&i| self.filter.matches(&self.library[i].kind))
            .filter(|&i| query.is_empty() || self.library[i].title.to_lowercase().contains(&query))
            .collect();
        shown.sort_by_key(|&i| self.library[i].title.to_lowercase());
        if self.sort_desc {
            shown.reverse();
        }
        shown
    }

    pub(crate) fn installed(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let shown = self.shown_wallpapers();

        let details = if self.selected.is_some() { theme::DETAILS_WIDTH } else { 0. };
        let width = f32::from(window.viewport_size().width)
            - theme::SIDEBAR_WIDTH
            - details
            - 2. * theme::PAGE_PAD;
        let columns = (((width + theme::GAP) / (theme::MIN_CELL + theme::GAP)) as usize).max(1);
        // Cards share the row evenly, so there is no ragged gap on the right.
        let side = ((width - (columns - 1) as f32 * theme::GAP) / columns as f32).max(80.);
        let row_height = side + theme::GAP;
        let rows = shown.len().div_ceil(columns);
        let source = if self.real { "Wallpapers downloaded to your system" } else { "Placeholder wallpapers (no Steam library found)" };

        let search = search_field(
            "installed-search",
            &self.search_focus,
            &self.library_query,
            "Search wallpapers...",
            360.,
            window,
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            if edit_text(&mut this.library_query, event, 60) {
                cx.notify();
            }
        }));

        let filter = pill("filter-kind", "sliders", self.filter.label(), true, self.filter != KindFilter::All)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let all = KindFilter::ALL;
                let next = all.iter().position(|&f| f == this.filter).map_or(0, |i| (i + 1) % all.len());
                this.filter = all[next];
                cx.notify();
            }));
        let sort = pill(
            "sort-name",
            if self.sort_desc { "arrow-down" } else { "arrow-up" },
            "Name",
            true,
            false,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.sort_desc = !this.sort_desc;
            cx.notify();
        }));

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(theme::PAGE_PAD))
            .pt(px(theme::PAGE_PAD))
            .gap_4()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_start()
                    .child(heading("Installed", source))
                    .child(ghost_button("refresh-library", "refresh", "Refresh").on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.refresh_library();
                            cx.notify();
                        },
                    ))),
            )
            .child(div().flex().justify_center().items_center().gap_2().child(search).child(filter).child(sort))
            .child(
                // Only the visible rows are built, so large libraries stay cheap.
                uniform_list(
                    "grid",
                    rows,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row| {
                                let cards: Vec<_> = shown
                                    .iter()
                                    .skip(row * columns)
                                    .take(columns)
                                    .map(|&i| this.card(i, side, cx))
                                    .collect();
                                div()
                                    .h(px(row_height))
                                    .flex()
                                    .gap(px(theme::GAP))
                                    .children(cards)
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1(),
            )
    }
}
