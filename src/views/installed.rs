use gpui::{
    ClickEvent, Context, Div, FontWeight, Stateful, Window, div, hsla, prelude::*, px, rgb,
    uniform_list,
};

use crate::{
    app::Shell,
    theme,
    types::KindFilter,
    ui::{artwork, button, heading},
};

impl Shell {
    /// One wallpaper tile in the grid.
    fn card(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let selected = self.selected == Some(index);
        div()
            .id(("card", index))
            .size(px(theme::CELL))
            .flex_none()
            .relative()
            .rounded_lg()
            .overflow_hidden()
            .border_2()
            .border_color(rgb(if selected { theme::FG } else { theme::BG }))
            .cursor_pointer()
            .child(artwork(wallpaper, index))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .px_2()
                    .py_1()
                    .bg(hsla(0., 0., 0., 0.65))
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(wallpaper.title.clone()),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.selected = Some(index);
                cx.notify();
            }))
    }

    pub(crate) fn installed(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let shown: Vec<usize> = (0..self.library.len())
            .filter(|&i| self.filter.matches(&self.library[i].kind))
            .collect();

        let details = if self.selected.is_some() { theme::DETAILS_WIDTH } else { 0. };
        let width =
            f32::from(window.viewport_size().width) - theme::SIDEBAR_WIDTH - details - 2. * theme::GAP;
        let columns = (((width + theme::GAP) / (theme::CELL + theme::GAP)) as usize).max(1);
        let rows = shown.len().div_ceil(columns);
        let source = if self.real { "from your Steam library" } else { "placeholders" };
        let subtitle = format!("{} wallpapers, {source}", shown.len());

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(theme::GAP))
            .gap_3()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading("Installed", subtitle))
                    .child(button("refresh-library", "Refresh", false).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.refresh_library();
                            cx.notify();
                        },
                    ))),
            )
            .child(div().flex().gap_2().children(KindFilter::ALL.iter().enumerate().map(
                |(i, &filter)| {
                    button(("filter", i), filter.label(), self.filter == filter).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.filter = filter;
                            cx.notify();
                        },
                    ))
                },
            )))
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
                                    .map(|&i| this.card(i, cx))
                                    .collect();
                                div()
                                    .flex()
                                    .gap(px(theme::GAP))
                                    .pb(px(theme::GAP))
                                    .children(cards)
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1(),
            )
    }
}
