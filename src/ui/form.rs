use crate::ui::keyboard::Keyboard as _;
use gpui::{hsla, Div, ElementId, IntoElement, Stateful, div, prelude::*, px, rgb};

use crate::{theme, ui::icon};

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

/// An on/off switch. Add `.on_click` to use it.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob = div()
        .size(px(16.))
        .rounded_full()
        .bg(rgb(if on { theme::accent_fg() } else { theme::muted() }));
    let mut track = div()
        .id(id)
        .keyboard_outline()
        .border_2()
        .border_color(hsla(0., 0., 0., 0.))
        .w(px(36.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(if on { theme::accent() } else { theme::raised() }));
    if on {
        track = track.justify_end();
    }
    track.child(knob)
}

/// A tick box. Add `.on_click` to use it.
pub fn checkbox(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard_outline()
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_2()
        .border_color(rgb(if on { theme::accent() } else { theme::muted() }))
        .when(on, |tick| tick.bg(rgb(theme::accent())).child(icon("check", 13., theme::accent_fg())))
        .cursor_pointer()
}
