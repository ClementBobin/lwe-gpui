use gpui::{Div, ElementId, SharedString, Stateful, div, hsla, prelude::*, px, rgb};

use crate::{theme, ui::icon};

fn base(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(32.))
        .rounded_lg()
        .cursor_pointer()
}

/// An outlined button. `on` gives it the accent tint (selected option). Add `.on_click` to use it.
pub fn button(id: impl Into<ElementId>, label: &'static str, on: bool) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
        .text_color(rgb(if on { theme::ACCENT } else { theme::FG }))
        .bg(rgb(if on { theme::ACCENT_SOFT } else { theme::CARD }))
        .hover(|style| style.bg(rgb(theme::RAISED)))
        .child(label)
}

/// The filled blue main action, with an optional icon.
pub fn primary_button(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: &'static str,
) -> Stateful<Div> {
    base(id)
        .px_4()
        .bg(rgb(theme::ACCENT))
        .text_color(rgb(theme::ACCENT_FG))
        .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)))
        .children(icon_name.map(|name| icon(name, 15., theme::ACCENT_FG)))
        .child(label)
}

/// The red outlined variant used for Stop.
pub fn danger_button(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: &'static str,
) -> Stateful<Div> {
    base(id)
        .px_4()
        .border_1()
        .border_color(rgb(0x5a2630))
        .text_color(rgb(theme::RED))
        .bg(rgb(0x1a1118))
        .hover(|style| style.bg(rgb(0x2a1620)))
        .children(icon_name.map(|name| icon(name, 15., theme::RED)))
        .child(label)
}

/// An outlined button with an icon and a label (for example Refresh).
pub fn ghost_button(id: impl Into<ElementId>, icon_name: &'static str, label: &'static str) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(theme::LINE))
        .hover(|style| style.bg(rgb(theme::RAISED)))
        .child(icon(icon_name, 15., theme::FG))
        .child(label)
}

/// A square button with only an icon.
pub fn icon_button(id: impl Into<ElementId>, icon_name: &'static str) -> Stateful<Div> {
    base(id)
        .size(px(32.))
        .hover(|style| style.bg(rgb(theme::RAISED)))
        .child(icon(icon_name, 16., theme::MUTED))
}

/// The round "x" that sits over the top right corner of a side panel. It is absolutely
/// positioned, so put it in the panel itself and not in the part that scrolls.
pub fn close_button(id: impl Into<ElementId>) -> Stateful<Div> {
    icon_button(id, "x").absolute().top_6().right_6().size(px(28.)).rounded_full().bg(hsla(0., 0., 0., 0.55))
}

/// A small rounded chip with a leading icon, a label and (optionally) a trailing chevron.
pub fn pill(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    label: impl Into<SharedString>,
    chevron: bool,
    on: bool,
) -> Stateful<Div> {
    let color = if on { theme::ACCENT } else { theme::FG };
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
        .bg(rgb(if on { theme::ACCENT_SOFT } else { theme::CARD }))
        .text_color(rgb(color))
        .hover(|style| style.bg(rgb(theme::RAISED)))
        .child(icon(icon_name, 14., color))
        .child(label.into())
        .children(chevron.then(|| icon("chevron-down", 13., theme::MUTED)))
}
