use gpui::{ClickEvent, Context, Div, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::Page,
    ui::icon,
};

impl Shell {
    /// The narrow icon rail on the left.
    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let logo = div()
            .size(px(28.))
            .mb_2()
            .flex()
            .items_center()
            .justify_center()
            .rounded_lg()
            .bg(rgb(theme::accent()))
            .child(div().size(px(12.)).rounded_full().border_2().border_color(rgb(theme::accent_fg())));

        div()
            .w(px(theme::SIDEBAR_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .py_3()
            .bg(rgb(theme::card()))
            .border_r_1()
            .border_color(rgb(theme::line()))
            .child(logo)
            .children(Page::ALL.iter().enumerate().map(|(i, &page)| {
                let active = self.page == page;
                div()
                    .id(("page", i))
                    .size(px(34.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(rgb(if active { theme::raised() } else { theme::card() }))
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(icon(page.icon(), 17., if active { theme::accent() } else { theme::muted() }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.page = page;
                        this.popup = None;
                        // The hidden view does not stay open behind your back.
                        if this.view_hidden {
                            this.show_hidden(false);
                        }
                        if page == Page::Workshop && !this.workshop.loaded {
                            this.fetch_workshop(cx);
                        }
                        cx.notify();
                    }))
            }))
    }
}
