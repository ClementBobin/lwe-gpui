use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, ClipboardItem, Context, Div, FontWeight, Stateful, div, hsla, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{icon, icon_button},
};

impl Shell {
    /// The "Debug Logs" window: the renderer's command line and its live output.
    pub(crate) fn logs_modal(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let target = self.target_name();
        let renderer = self.renderer_key(&target);
        let lines = self.backend.log_lines_for(&renderer);
        let command = self.backend.command_for(&renderer);
        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let copy_command = command.clone();

        let command_box = div()
            .flex()
            .items_start()
            .gap_3()
            .p_3()
            .rounded_lg()
            .bg(rgb(theme::bg()))
            .border_1()
            .border_color(rgb(theme::line()))
            .text_xs()
            .font_family("monospace")
            .text_color(rgb(theme::muted()))
            .child(
                div().flex_1().min_w_0().child(if command.is_empty() {
                    format!("No renderer is running on {target}.")
                } else {
                    format!("$ {command}")
                }),
            )
            .child(icon_button("copy-command", "copy").size(px(22.)).on_click(cx.listener(
                move |_, _: &ClickEvent, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy_command.clone()));
                },
            )));

        let output = div()
            .id("log-output")
            .h(px(360.))
            .overflow_y_scroll()
            .p_3()
            .rounded_lg()
            .bg(rgb(theme::bg()))
            .border_1()
            .border_color(rgb(theme::line()))
            .text_xs()
            .font_family("monospace")
            .flex()
            .flex_col()
            .children(lines.into_iter().map(|line| {
                let color = if line.is_error { theme::amber() } else { theme::fg() };
                let tag = if line.is_error { "[stderr]" } else { "[stdout]" };
                div().text_color(rgb(color)).child(format!("{tag} {}", line.text))
            }));

        let panel = div()
            .id("logs-panel")
            .track_focus(&self.popup_focus)
            .tab_group()
            .w(px(860.))
            .max_w_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            // Clicks inside the panel must not reach the backdrop.
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("terminal", 18., theme::fg()))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .child(format!("Debug Logs — {}", self.target_name())),
                            ),
                    )
                    .child(icon_button("close-logs", "x").on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.show_logs = false;
                            cx.notify();
                        },
                    ))),
            )
            .child(div().text_color(rgb(theme::muted())).child("Real-time process output from linux-wallpaperengine"))
            .child(command_box)
            .child(output)
            .child(
                div().flex().justify_end().child(
                    div()
                        .id("copy-logs")
                        .keyboard()
                        .flex()
                        .items_center()
                        .gap_2()
                        .h(px(32.))
                        .px_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(theme::line()))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme::raised())))
                        .child(icon("copy", 14., theme::fg()))
                        .child("Copy Logs")
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        })),
                ),
            );

        div()
            .id("logs-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .bg(hsla(0., 0., 0., 0.6))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_logs = false;
                cx.notify();
            }))
            .child(panel)
    }
}
