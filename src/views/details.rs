use gpui::{ClickEvent, Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{artwork, button, fact},
};

impl Shell {
    /// The side panel for the selected wallpaper.
    pub(crate) fn details(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let wallpaper = &self.library[index];
        let running = self.active == Some(index);
        let action = button("apply", if running { "Stop" } else { "Apply" }, true)
            .justify_center()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if running {
                    this.stop();
                } else {
                    this.apply(index);
                }
                cx.notify();
            }));
        let close = button("close", "Close", false)
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.selected = None;
                cx.notify();
            }));

        div()
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(theme::CARD))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .h(px(theme::DETAILS_WIDTH - 32.))
                    .flex_none()
                    .rounded_lg()
                    .overflow_hidden()
                    .child(artwork(wallpaper, index)),
            )
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(wallpaper.title.clone()))
            .child(action)
            .child(fact("Target", self.target_name()))
            .child(fact("Type", wallpaper.kind.clone()))
            .child(fact("Tags", wallpaper.tags.clone()))
            .child(close)
    }
}
