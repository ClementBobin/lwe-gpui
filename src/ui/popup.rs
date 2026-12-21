<<<<<<< HEAD
use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px, rgb};
=======
use gpui::{AnyView, App, Context, Div, ElementId, Render, SharedString, Stateful, Window, div, prelude::*, px, rgb};
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289

use crate::{theme, ui::icon};

/// A small uppercase-style caption of a menu ("SORT BY", "TAGS"). Pass it in capitals.
pub fn popup_label(text: impl Into<SharedString>) -> Div {
<<<<<<< HEAD
    div().text_xs().text_color(rgb(theme::MUTED)).child(text.into())
=======
    div().text_xs().text_color(rgb(theme::muted())).child(text.into())
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
}

/// A thin line between the blocks of a menu.
pub fn popup_rule() -> Div {
<<<<<<< HEAD
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::LINE))
=======
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
}

/// One selectable line of a menu, with a check on the right when `selected`.
/// Add `.on_click` to use it.
pub fn popup_item(id: impl Into<ElementId>, selected: bool, content: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_2()
        .h(px(28.))
        .px_3()
        .rounded_md()
        .cursor_pointer()
<<<<<<< HEAD
        .hover(|style| style.bg(rgb(theme::RAISED)))
        .child(content)
        .children(selected.then(|| icon("check", 13., theme::FG)))
=======
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(content)
        .children(selected.then(|| icon("check", 13., theme::fg())))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
}

/// A small colored dot, like the compatibility dot.
pub fn color_dot(color: u32) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(rgb(color))
}
<<<<<<< HEAD
=======

/// The small text bubble shown when hovering a button.
struct TextTooltip(SharedString);

impl Render for TextTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .text_xs()
            .text_color(rgb(theme::fg()))
            .child(self.0.clone())
    }
}

/// For `.tooltip(tooltip("Uninstall"))` on any element with an id.
pub fn tooltip(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| cx.new(|_| TextTooltip(text.into())).into()
}
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
