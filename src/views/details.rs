use gpui::{ClickEvent, Context, Div, Stateful, FontWeight, div, hsla, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{artwork, button, danger_button, fact_icon, icon, icon_button, primary_button},
};

impl Shell {
    /// The side panel for the selected wallpaper.
    pub(crate) fn details(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let wallpaper = &self.library[index];
        let running = self.active == Some(index);
        let action = if running {
            danger_button("apply", Some("square"), "Stop")
        } else {
            primary_button("apply", Some("monitor"), "Apply")
        }
        .flex_1()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if running {
                let target = this.target_name();
                this.stop_screen(&target);
            } else {
                this.apply(index);
            }
            cx.notify();
        }));

        let cover = div()
            .relative()
            .h(px(theme::DETAILS_WIDTH - 32.))
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .child(artwork(wallpaper, index))
            .child(
                div().absolute().top_2().right_2().child(
                    icon_button("close", "x")
                        .size(px(28.))
                        .rounded_full()
                        .bg(hsla(0., 0., 0., 0.55))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.selected = None;
                            cx.notify();
                        })),
                ),
            );

        let tags = if wallpaper.tags.is_empty() { "None".to_string() } else { wallpaper.tags.clone() };
        let kind = {
            let mut kind = wallpaper.kind.clone();
            if let Some(first) = kind.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            kind
        };

        div()
            .id("details-panel")
            .overflow_y_scroll()
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(rgb(theme::CARD))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child(wallpaper.title.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_color(rgb(theme::MUTED))
                            .child(icon("monitor", 12., theme::MUTED))
                            .child(format!("Applies to {}", self.target_name())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(action)
                    .children((self.displays.len() > 1).then(|| {
                        button("apply-all", "All screens", false).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.apply_all(index);
                                cx.notify();
                            },
                        ))
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .child(fact_icon("layers", "Type", kind))
                    .child(fact_icon("tag", "Tags", tags)),
            )
            .child(self.audio_section(index, cx))
    }
}
