use gpui::{Div, ElementId, FontWeight, IntoElement, Stateful, div, prelude::*, px, rgb};

use crate::theme;

/// A card with a title and rows.
pub fn section(title: &'static str, rows: Vec<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .rounded_lg()
        .bg(rgb(theme::CARD))
        .border_1()
        .border_color(rgb(theme::LINE))
        .child(div().pb_2().text_base().font_weight(FontWeight::BOLD).child(title))
        .children(rows)
}

/// A label on the left and a control on the right.
pub fn row(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .py_1()
        .child(label)
        .child(control)
}

/// An on/off switch. Add `.on_click` to use it.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob = div()
        .size(px(16.))
        .rounded_full()
        .bg(rgb(if on { theme::BG } else { theme::MUTED }));
    let mut track = div()
        .id(id)
        .w(px(36.))
        .h(px(20.))
        .flex()
        .items_center()
        .px(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(if on { theme::FG } else { theme::RAISED }));
    if on {
        track = track.justify_end();
    }
    track.child(knob)
}
