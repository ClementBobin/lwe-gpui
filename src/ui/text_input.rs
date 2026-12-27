use gpui::{Div, FocusHandle, KeyDownEvent, Stateful, Window, div, prelude::*, px, rgb};

use crate::{theme, ui::icon};

/// Applies a key press to a single-line text. Returns true when the text changed.
/// Handles typing and backspace only (no cursor movement, selection, paste or IME).
pub fn edit_text(text: &mut String, event: &KeyDownEvent, max: usize) -> bool {
    let key = &event.keystroke;
    if key.key == "backspace" {
        return text.pop().is_some();
    }
    if key.modifiers.control || key.modifiers.platform {
        return false;
    }
    match &key.key_char {
        Some(typed) if !typed.chars().any(char::is_control) && text.chars().count() < max => {
            text.push_str(typed);
            true
        }
        _ => false,
    }
}

/// A box that takes focus when clicked. Add `.on_key_down` and call `edit_text` in it.
pub fn text_field(
    id: &'static str,
    focus: &FocusHandle,
    text: &str,
    placeholder: &'static str,
    width: f32,
    window: &Window,
) -> Stateful<Div> {
    let focused = focus.is_focused(window);
    let click_focus = focus.clone();
    let shown = if text.is_empty() && !focused {
        div().text_color(rgb(theme::muted())).child(placeholder)
    } else {
        div().child(format!("{text}{}", if focused { "|" } else { "" }))
    };
    div()
        .id(id)
        .track_focus(&focus.clone().tab_index(0).tab_stop(true))
        .w(px(width))
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(theme::card()))
        .border_1()
        .border_color(rgb(if focused { theme::fg() } else { theme::line() }))
        .cursor_text()
        .child(shown)
        .on_click(move |_, window, cx| window.focus(&click_focus, cx))
}

/// Like `text_field`, but rounded, taller and with a magnifier. Used for the search boxes.
pub fn search_field(
    id: &'static str,
    focus: &FocusHandle,
    text: &str,
    placeholder: &'static str,
    width: f32,
    window: &Window,
) -> Stateful<Div> {
    let focused = focus.is_focused(window);
    let click_focus = focus.clone();
    let shown = if text.is_empty() && !focused {
        div().text_color(rgb(theme::muted())).child(placeholder)
    } else {
        div().child(format!("{text}{}", if focused { "|" } else { "" }))
    };
    div()
        .id(id)
        .track_focus(&focus.clone().tab_index(0).tab_stop(true))
        .w(px(width))
        .h(px(40.))
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .rounded_xl()
        .bg(rgb(theme::card()))
        .border_1()
        .border_color(rgb(if focused { theme::accent() } else { theme::line() }))
        .cursor_text()
        .child(icon("search", 15., theme::muted()))
        .child(shown)
        .on_click(move |_, window, cx| window.focus(&click_focus, cx))
}
