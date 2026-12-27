//! The navigation of the three layouts: labelled sidebar, icon rail, and top tabs.

use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, FontWeight, Stateful, Window, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    theme,
    types::Page,
    ui::{icon, motion, tooltip},
};

/// Height of a sidebar or rail entry, with the gap under it.
const ROW: f32 = 48.;
/// Width of a top tab, with the gap after it.
const TAB: f32 = 132.;

fn position(page: Page) -> f32 {
    Page::ALL.iter().position(|&p| p == page).unwrap_or(0) as f32
}

fn logo() -> Div {
    div()
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .bg(rgb(theme::accent()))
        .child(div().size(px(12.)).rounded_full().border_2().border_color(rgb(theme::accent_fg())))
}

impl Shell {
    /// One entry of any of the three navigations. The marker behind it is drawn separately.
    fn nav_entry(&self, i: usize, page: Page, label: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let color = if self.page == page { theme::accent() } else { theme::muted() };
        div()
            .id(("page", i))
            .keyboard()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .rounded_lg()
            .border_1()
            .border_color(gpui::hsla(0., 0., 0., 0.))
            .cursor_pointer()
            .text_color(rgb(if self.page == page { theme::accent() } else { theme::fg() }))
            .hover(|style| style.border_color(rgb(theme::line())))
            .child(icon(page.icon(), 18., color))
            .children(label.then(|| page.label()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.go_to(page, cx)))
    }

    /// Opens and closes the renderer log.
    pub(crate) fn logs_button(&self, id: &'static str, label: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .keyboard()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .h(px(36.))
            .min_w(px(36.))
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::line()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon("terminal", 16., theme::muted()))
            .when(label, |button| button.px_3().child("Renderer logs"))
            .when(!label, |button| button.tooltip(tooltip("Renderer logs")))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_logs = !this.show_logs;
                cx.notify();
            }))
    }

    /// The column on the left: labelled, or a rail of icons with tooltips.
    pub(crate) fn side_nav(&self, labeled: bool, cx: &mut Context<Self>) -> Div {
        let marker = div().absolute().left_0().w_full().h(px(ROW - 4.)).rounded_lg().bg(rgb(theme::accent_soft()));
        let entries = div()
            .relative()
            .flex()
            .flex_col()
            .gap_1()
            .child(motion::glide(
                marker,
                ("nav-marker", self.page as usize),
                position(self.page_from) * ROW,
                position(self.page) * ROW,
                |marker, y| marker.top(px(y)),
            ))
            .children(Page::ALL.iter().enumerate().map(|(i, &page)| {
                let entry = self.nav_entry(i, page, labeled, cx).h(px(ROW - 4.));
                if labeled {
                    entry.px_3()
                } else {
                    entry.justify_center().w(px(48.)).tooltip(tooltip(page.label()))
                }
            }));

        let brand = div()
            .flex()
            .items_center()
            .gap_2()
            .pb_3()
            .child(logo())
            .children(labeled.then(|| div().font_weight(FontWeight::BOLD).child("Wallpaper Engine")));

        div()
            .w(px(theme::nav_width()))
            .flex_none()
            .flex()
            .flex_col()
            .when(!labeled, |nav| nav.items_center())
            .px_2()
            .py_3()
            .bg(rgb(theme::card()))
            .border_r_1()
            .border_color(rgb(theme::line()))
            .child(brand)
            .child(entries)
            .child(div().flex_1())
            .child(self.logs_button("nav-logs", labeled, cx))
    }

    /// The bar across the top with the pages as tabs.
    pub(crate) fn top_nav(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let marker = div().absolute().top_0().w(px(TAB - 4.)).h_full().rounded_full().bg(rgb(theme::accent_soft()));
        let tabs = div()
            .relative()
            .flex()
            .gap_1()
            .child(motion::glide(
                marker,
                ("tab-marker", self.page as usize),
                position(self.page_from) * TAB,
                position(self.page) * TAB,
                |marker, x| marker.left(px(x)),
            ))
            .children(Page::ALL.iter().enumerate().map(|(i, &page)| {
                self.nav_entry(i, page, true, cx).justify_center().w(px(TAB - 4.)).h(px(36.)).rounded_full()
            }));
        let wide = f32::from(window.viewport_size().width) >= 920.;

        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_2()
            .bg(rgb(theme::card()))
            .border_b_1()
            .border_color(rgb(theme::line()))
            .child(logo())
            .children(wide.then(|| div().font_weight(FontWeight::BOLD).child("Wallpaper Engine")))
            .child(tabs)
    }
}
