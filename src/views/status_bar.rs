//! The playback bar: a footer under the window, or a floating dock in the tabs layout.

use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::Command,
    ui::{icon, icon_button, motion, tooltip},
};

/// A button of the bar. Dimmed when there is nothing for it to act on.
fn control(id: &'static str, icon_name: &'static str, tip: &'static str, enabled: bool) -> Stateful<Div> {
    icon_button(id, icon_name)
        .size(px(32.))
        .border_1()
        .border_color(rgb(theme::line()))
        .tooltip(tooltip(tip))
        .when(!enabled, |button| button.opacity(0.4).cursor_default())
}

impl Shell {
    /// One chip per monitor with what it shows; picking one makes it the target of Apply.
    fn monitor_chips(&self, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        self.displays
            .iter()
            .enumerate()
            .map(|(i, display)| {
                let target = i == self.target;
                let shown = self.wallpaper_on(&display.name).map(|w| self.library[w].title.clone());
                let text = format!("{}: {}", display.name, shown.unwrap_or_else(|| "nothing".to_string()));
                div()
                    .id(("monitor-chip", i))
                    .keyboard()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .max_w(px(240.))
                    .px_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(if target { theme::accent() } else { theme::line() }))
                    .bg(rgb(if target { theme::accent_soft() } else { theme::card() }))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(icon("monitor", 14., theme::muted()))
                    .child(div().min_w_0().truncate().child(text))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_target(i);
                        cx.notify();
                    }))
            })
            .collect()
    }

    /// Monitors and what plays on the left; pause, mute, volume and stop on the right.
    pub(crate) fn status_bar(&self, floating: bool, cx: &mut Context<Self>) -> Div {
        let total = self.displays.len();
        let playing = self.displays.iter().filter(|display| self.wallpaper_on(&display.name).is_some()).count();
        let running = playing > 0;
        let muted = self.settings.mute_audio;
        let label = match (running, self.paused) {
            (false, _) => self.status.to_string(),
            (true, true) => "Paused".to_string(),
            (true, false) => "Playing".to_string(),
        };

        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                control(
                    "toggle-pause",
                    if self.paused { "play" } else { "pause" },
                    if self.paused { "Resume" } else { "Pause all" },
                    running,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.run_command(Command::TogglePause, cx))),
            )
            .child(
                control("toggle-mute", if muted { "volume-x" } else { "volume-2" }, if muted { "Unmute" } else { "Mute" }, true)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.run_command(Command::ToggleMute, cx))),
            )
            .child(self.volume_slider("bar-volume", self.settings.volume, 96., |this, value| this.settings.volume = value, cx))
            .child(control("stop-latest", "square", "Stop the latest wallpaper", running).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.stop_latest();
                    this.sync_tray();
                    cx.notify();
                },
            )))
            .children(floating.then(|| self.logs_button("dock-logs", false, cx)));

        let bar = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .min_h(px(52.))
            .bg(rgb(theme::card()))
            .border_color(rgb(theme::line()))
            .text_xs()
            .children(self.monitor_chips(cx))
            .child(
                div()
                    .px_2()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(theme::raised()))
                    .text_color(rgb(theme::muted()))
                    .child(format!("{playing}/{total} active")),
            )
            .children((running && !self.paused).then(motion::equalizer))
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(theme::muted())).child(label))
            .child(controls);

        if floating {
            bar.mx_4().mb_3().border_1().rounded_xl().shadow_lg()
        } else {
            bar.border_t_1()
        }
    }
}
