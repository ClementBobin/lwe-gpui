use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::Command,
    ui::{icon, icon_button},
};

/// A button of the bar. Dimmed when there is nothing for it to act on.
fn control(id: &'static str, icon_name: &'static str, enabled: bool) -> Stateful<Div> {
    icon_button(id, icon_name).size(px(28.)).when(!enabled, |button| button.opacity(0.4).cursor_default())
}

impl Shell {
    /// Target monitor, how many monitors play and the wallpaper on the left; pause, mute and
    /// stop on the right.
    pub(crate) fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let (dot, label) = match self.active {
            Some(index) => (theme::green(), self.library[index].title.clone()),
            None => (theme::muted(), self.status.to_string()),
        };
        let total = self.displays.len();
        let playing = self.displays.iter().filter(|display| self.wallpaper_on(&display.name).is_some()).count();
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
                    .child(self.target_name())
                    .child(
                        div()
                            .px_2()
                            .rounded_full()
                            .bg(rgb(theme::raised()))
                            .child(format!("{playing}/{total} active")),
                    ),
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
        let running = playing > 0;
        let muted = self.settings.mute_audio;
        let right = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                control("toggle-pause", if self.paused { "play" } else { "pause" }, running).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.run_command(Command::TogglePause, cx),
                )),
            )
            .child(
                control("toggle-mute", if muted { "volume-x" } else { "volume-2" }, true).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| this.run_command(Command::ToggleMute, cx),
                )),
            )
            .child(control("stop-latest", "square", running).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.stop_latest();
                this.sync_tray();
                cx.notify();
            })));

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
