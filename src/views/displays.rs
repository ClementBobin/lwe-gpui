use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    ui::{artwork, button, heading, section},
};

const MAP_WIDTH: f32 = 640.;
const MAP_HEIGHT: f32 = 220.;

impl Shell {
    /// The monitor layout, drawn to scale. Clicking a monitor makes it the target of Apply.
    fn monitor_map(&self, cx: &mut Context<Self>) -> Div {
        let min_x = self.displays.iter().map(|d| d.x).min().unwrap_or(0);
        let min_y = self.displays.iter().map(|d| d.y).min().unwrap_or(0);
        let max_x = self.displays.iter().map(|d| d.x + d.width as i32).max().unwrap_or(1);
        let max_y = self.displays.iter().map(|d| d.y + d.height as i32).max().unwrap_or(1);
        let total_w = ((max_x - min_x) as f32).max(1.);
        let total_h = ((max_y - min_y) as f32).max(1.);
        let scale = (MAP_WIDTH / total_w).min(MAP_HEIGHT / total_h);

        let monitors: Vec<Stateful<Div>> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| {
                let picture = match self.wallpaper_on(&display.name) {
                    Some(wallpaper) => artwork(&self.library[wallpaper], wallpaper),
                    None => div().size_full().bg(rgb(theme::raised())).into_any_element(),
                };
                div()
                    .id(("monitor", i))
                    .absolute()
                    .left(px((display.x - min_x) as f32 * scale))
                    .top(px((display.y - min_y) as f32 * scale))
                    .w(px(display.width as f32 * scale))
                    .h(px(display.height as f32 * scale))
                    .rounded_md()
                    .overflow_hidden()
                    .border_2()
                    .border_color(rgb(if self.target == i { theme::fg() } else { theme::line() }))
                    .cursor_pointer()
                    .child(picture)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .px_2()
                            .py_1()
                            .bg(gpui::hsla(0., 0., 0., 0.65))
                            .text_sm()
                            .child(display.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_target(i);
                        cx.notify();
                    }))
            })
            .collect();

        div()
            .relative()
            .w(px(total_w * scale))
            .h(px(total_h * scale))
            .children(monitors)
    }

    pub(crate) fn displays_page(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let source = if self.displays_real {
            "Click a monitor to choose where Apply puts the wallpaper."
        } else {
            "No monitors detected (needs a Wayland compositor with xdg-output, or an X server with RandR). Showing a placeholder; Apply is simulated."
        };

        let rows: Vec<Div> = self
            .displays
            .iter()
            .enumerate()
            .map(|(i, display)| {
                let running = match self.wallpaper_on(&display.name) {
                    Some(wallpaper) => self.library[wallpaper].title.clone(),
                    None => "No wallpaper".to_string(),
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .py_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(format!("{}{}", display.name, if display.primary { "  (primary)" } else { "" }))
                            .child(
                                div()
                                    .text_color(rgb(theme::muted()))
                                    .child(format!("{} x {} at {}, {}", display.width, display.height, display.x, display.y)),
                            ),
                    )
                    .child(div().min_w_0().truncate().text_color(rgb(theme::muted())).child(running))
                    .child(
                        button(("target", i), if self.target == i { "Target" } else { "Use as target" }, self.target == i)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.set_target(i);
                                cx.notify();
                            })),
                    )
            })
            .collect();

        div()
            .id("displays")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p(px(theme::PAGE_PAD))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading("Displays", source))
                    .child(button("refresh-displays", "Refresh", false).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.refresh_displays();
                            cx.notify();
                        },
                    ))),
            )
            .child(section("Monitor layout", vec![self.monitor_map(cx)]))
            .child(section("Monitors", rows))
    }
}
