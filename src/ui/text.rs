use gpui::{Div, FontWeight, SharedString, div, prelude::*, rgb};

use crate::theme;

/// Page title with a muted line under it.
pub fn heading(title: &'static str, subtitle: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .child(div().text_2xl().font_weight(FontWeight::BOLD).child(title))
        .child(div().text_color(rgb(theme::MUTED)).child(subtitle.into()))
}

/// A "label ... value" row.
pub fn fact(label: &'static str, value: String) -> Div {
    div()
        .flex()
        .justify_between()
        .gap_3()
        .child(div().text_color(rgb(theme::MUTED)).child(label))
        .child(div().min_w_0().truncate().child(value))
}
