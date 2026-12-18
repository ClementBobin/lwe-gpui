use gpui::{Div, ElementId, Stateful, div, prelude::*, rgb};

use crate::theme;

/// A flat button. `on` gives it the raised background. Add `.on_click` to use it.
pub fn button(id: impl Into<ElementId>, label: &'static str, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .px_3()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .bg(rgb(if on { theme::RAISED } else { theme::BG }))
        .hover(|style| style.bg(rgb(theme::LINE)))
        .child(label)
}
