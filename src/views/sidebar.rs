use gpui::{ClickEvent, Context, Div, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::Page,
    ui::button,
};

impl Shell {
    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .w(px(theme::SIDEBAR_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .children(Page::ALL.iter().enumerate().map(|(i, &page)| {
                button(("page", i), page.label(), self.page == page).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.page = page;
                        if page == Page::Workshop && !this.workshop.loaded {
                            this.fetch_workshop(cx);
                        }
                        cx.notify();
                    },
                ))
            }))
    }
}
