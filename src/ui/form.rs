use gpui::{Div, ElementId, FontWeight, IntoElement, Stateful, div, prelude::*, px, rgb};

use crate::{theme, ui::icon};

/// The icon shown next to a section title.
fn section_icon(title: &str) -> Option<&'static str> {
    match title {
        "General" => Some("settings"),
        "Audio" => Some("volume-2"),
        "Display" | "Monitors" | "Monitor layout" => Some("monitor"),
        "Performance" => Some("gauge"),
        "Compatibility" => Some("shield-check"),
        _ => None,
    }
}

/// A card with a title and rows separated by thin lines.
pub fn section(title: &'static str, rows: Vec<Div>) -> Div {
    let header = div()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .children(section_icon(title).map(|name| {
            div()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .bg(rgb(theme::raised()))
                .child(icon(name, 16., theme::muted()))
        }))
        .child(div().text_base().font_weight(FontWeight::BOLD).child(title));
    div()
        .flex()
        .flex_col()
        .flex_none()
        .rounded_xl()
        .overflow_hidden()
        .bg(rgb(theme::card()))
        .border_1()
        .border_color(rgb(theme::line()))
        .child(header)
        .children(rows.into_iter().map(|row| {
            row.px_4().py_3().border_t_1().border_color(rgb(theme::line()))
        }))
}

/// A label on the left and a control on the right.
pub fn row(label: &'static str, control: impl IntoElement) -> Div {
    row_with(label, control)
}

/// Like `row`, for a label that is more than plain text (a chevron, a second line).
pub fn row_with(label: impl IntoElement, control: impl IntoElement) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .gap_3()
        .child(label)
        .child(control)
}

/// A card of the Settings page: an icon tile, a title and a subtitle, then compact rows.
pub fn settings_card(icon_name: &'static str, title: &'static str, subtitle: &'static str, rows: Vec<Div>) -> Div {
    let header = div()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .size(px(36.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .bg(rgb(theme::raised()))
                .child(icon(icon_name, 16., theme::muted())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().text_base().font_weight(FontWeight::BOLD).child(title))
                .child(div().text_color(rgb(theme::muted())).child(subtitle)),
        );
    div()
        .flex()
        .flex_col()
        .flex_none()
        .rounded_xl()
        .overflow_hidden()
        .bg(rgb(theme::card()))
        .border_1()
        .border_color(rgb(theme::line()))
        .child(header)
        .children(rows.into_iter().map(|row| row.px_4().py_2().min_h(px(40.)).border_t_1().border_color(rgb(theme::line()))))
}

/// An on/off switch. Add `.on_click` to use it.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob = div()
        .size(px(16.))
        .rounded_full()
        .bg(rgb(if on { theme::accent_fg() } else { theme::muted() }));
    let mut track = div()
        .id(id)
        .w(px(36.))
        .h(px(20.))
        .flex()
        .items_center()
        .px(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(if on { theme::accent() } else { theme::raised() }));
    if on {
        track = track.justify_end();
    }
    track.child(knob)
}
