use crate::ui::keyboard::Keyboard as _;
use gpui::{Div, ElementId, SharedString, Stateful, div, hsla, prelude::*, px, rgb};

use crate::{theme, ui::icon};

fn base(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(32.))
        .rounded_lg()
        .cursor_pointer()
}

/// An outlined button. `on` gives it the accent tint (selected option). Add `.on_click` to use it.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(if on { theme::accent() } else { theme::line() }))
        .text_color(rgb(if on { theme::accent() } else { theme::fg() }))
        .bg(rgb(if on { theme::accent_soft() } else { theme::card() }))
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(label.into())
}

/// The filled blue main action, with an optional icon.
pub fn primary_button(
    id: impl Into<ElementId>,
    icon_name: Option<&'static str>,
    label: &'static str,
) -> Stateful<Div> {
    base(id)
        .px_4()
        .bg(rgb(theme::accent()))
        .text_color(rgb(theme::accent_fg()))
        .border_2()
        .border_color(rgb(theme::accent()))
        .hover(|style| style.bg(rgb(theme::accent_hover())))
        .focus_visible(|style| style.border_color(rgb(theme::fg())).bg(rgb(theme::accent_hover())))
        .children(icon_name.map(|name| icon(name, 15., theme::accent_fg())))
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
        .border_color(rgb(theme::red_border()))
        .text_color(rgb(theme::red()))
        .bg(rgb(theme::red_bg()))
        .hover(|style| style.bg(rgb(theme::red_bg_hover())))
        .children(icon_name.map(|name| icon(name, 15., theme::red())))
        .child(label)
}

/// An outlined button with an icon and a label in `color`.
pub fn tinted_button(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    label: impl Into<SharedString>,
    color: u32,
) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(theme::line()))
        .text_color(rgb(color))
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(icon(icon_name, 15., color))
        .child(label.into())
}

/// An outlined button with an icon and a label (for example Refresh).
pub fn ghost_button(id: impl Into<ElementId>, icon_name: &'static str, label: &'static str) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(theme::line()))
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(icon(icon_name, 15., theme::fg()))
        .child(label)
}

/// The destructive variant: red on a soft red ground, for what cannot be undone.
pub fn destructive_button(id: impl Into<ElementId>, icon_name: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(theme::red_border()))
        .bg(rgb(theme::red_bg()))
        .text_color(rgb(theme::red_text()))
        .hover(|style| style.bg(rgb(theme::red_bg_hover())))
        .child(icon(icon_name, 15., theme::red_text()))
        .child(label.into())
}

/// A square button with only an icon.
pub fn icon_button(id: impl Into<ElementId>, icon_name: &'static str) -> Stateful<Div> {
    base(id)
        .size(px(32.))
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(icon(icon_name, 16., theme::muted()))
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
    let color = if on { theme::accent() } else { theme::fg() };
    base(id)
        .px_3()
        .border_1()
        .border_color(rgb(if on { theme::accent() } else { theme::line() }))
        .bg(rgb(if on { theme::accent_soft() } else { theme::card() }))
        .text_color(rgb(color))
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(icon(icon_name, 14., color))
        .child(label.into())
        .children(chevron.then(|| icon("chevron-down", 13., theme::muted())))
}
