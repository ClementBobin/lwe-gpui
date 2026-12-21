use gpui::{ClickEvent, Context, Div, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{icon, icon_button},
};

impl Shell {
    /// Target monitor and active wallpaper on the left; logs and mute on the right.
    pub(crate) fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let (dot, label) = match self.active {
            Some(index) => (theme::green(), self.library[index].title.clone()),
            None => (theme::muted(), self.status.to_string()),
        };
        let left = div()
            .flex()
            .items_center()
            .gap_3()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("monitor", 14., theme::muted()))
                    .child(self.target_name()),
            )
            .child(div().w(px(1.)).h(px(14.)).bg(rgb(theme::line())))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(div().size(px(7.)).flex_none().rounded_full().bg(rgb(dot)))
                    .child(div().truncate().child(label)),
            );
        let muted = self.settings.mute_audio;
        let right = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                icon_button("show-logs", "terminal").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.show_logs = !this.show_logs;
                    cx.notify();
                })),
            )
            .child(self.volume_slider(
                "status-volume",
                self.settings.volume,
                80.,
                |this, value| this.settings.volume = value,
                cx,
            ))
            .child(
                icon_button("toggle-mute", if muted { "volume-x" } else { "volume-2" }).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.settings.mute_audio = !this.settings.mute_audio;
                        this.commit_playback();
                        cx.notify();
                    },
                )),
            );

        div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .bg(rgb(theme::card()))
            .border_t_1()
            .border_color(rgb(theme::line()))
            .text_xs()
            .text_color(rgb(theme::muted()))
            .child(left)
            .child(right)
    }
}
