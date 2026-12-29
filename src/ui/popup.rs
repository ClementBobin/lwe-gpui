use crate::ui::keyboard::Keyboard as _;
use gpui::{AnyView, App, Context, Div, ElementId, FocusHandle, Render, SharedString, Stateful, Window, div, prelude::*, px, rgb};

use crate::{theme, ui::icon};

/// A small uppercase-style caption of a menu ("SORT BY", "TAGS"). Pass it in capitals.
pub fn popup_label(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(theme::muted())).child(text.into())
}

/// A thin line between the blocks of a menu.
pub fn popup_rule() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line()))
}

/// One selectable line of a menu, with a check on the right when `selected`.
/// Add `.on_click` to use it.
pub fn popup_item(id: impl Into<ElementId>, selected: bool, content: Div) -> Stateful<Div> {
    div()
        .id(id)
        .keyboard()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_2()
        .h(px(28.))
        .px_3()
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::raised())))
        .child(content)
        .children(selected.then(|| icon("check", 13., theme::fg())))
}

/// The box of a drop-down, under the button that opens it. Put it in a `relative` parent,
/// inside `deferred`, and add the lines.
pub fn menu_panel(id: &'static str, focus: &FocusHandle, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .track_focus(focus)
        .tab_group()
        .absolute()
        .top_10()
        .right_0()
        .w(px(width))
        .max_h(px(320.))
        .overflow_y_scroll()
        .occlude()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .rounded_lg()
        .bg(rgb(theme::card()))
        .border_1()
        .border_color(rgb(theme::line()))
}

/// A small colored dot, like the compatibility dot.
pub fn color_dot(color: u32) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(rgb(color))
}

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
