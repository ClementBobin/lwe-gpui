use gpui::{Div, FontWeight, div, prelude::*, rgb};

use crate::{theme, ui::icon};

/// The title at the top of a page.
pub fn page_title(title: &'static str) -> Div {
    div().text_xl().font_weight(FontWeight::BOLD).child(title)
}

/// A "icon label ... value" row for the details panel.
pub fn fact_icon(icon_name: &'static str, label: &'static str, value: String) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(theme::muted()))
                .child(icon(icon_name, 14., theme::muted()))
                .child(label),
        )
        .child(div().min_w_0().truncate().child(value))
}

/// A "Tags" label with the tags as small rounded chips. Empty when there are no tags.
pub fn tag_chips(tags: Vec<String>) -> Option<Div> {
    (!tags.is_empty()).then(|| {
        div().flex().flex_col().gap_2().child(div().text_color(rgb(theme::muted())).child("Tags")).child(
            div().flex().flex_wrap().gap_1().children(tags.into_iter().map(|tag| {
                div()
                    .px_2()
                    .py_0p5()
                    .rounded_full()
                    .text_xs()
                    .bg(rgb(theme::raised()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .child(tag)
            })),
        )
    })
}
