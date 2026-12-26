use crate::ui::keyboard::Keyboard as _;
use std::rc::Rc;

use gpui::{
    App, Div, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Stateful, Window, div, prelude::*, px, rgb,
};

use crate::theme;

/// A 0-100 slider in steps of 5. Click or drag to change it.
///
/// `set` runs on every change while dragging (cheap updates only); `commit` runs once when the
/// mouse is released, which is the moment to do expensive work such as restarting a renderer.
pub fn slider(
    id: &'static str,
    value: u8,
    width: f32,
    set: impl Fn(u8, &mut Window, &mut App) + 'static,
    commit: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    const STEPS: usize = 20;
    stepper(id, 0, f32::from(value.min(100)) / 100., width, STEPS, move |step, window, cx| set((step * 100 / STEPS) as u8, window, cx), commit)
}

/// A slider with `steps` stops. `fraction` (0 to 1) is where the knob sits, and `set` gets the
/// number of the stop (0 to `steps`, at most 63). `instance` tells apart sliders that share an `id`.
pub fn stepper(
    id: &'static str,
    instance: usize,
    fraction: f32,
    width: f32,
    steps: usize,
    set: impl Fn(usize, &mut Window, &mut App) + 'static,
    commit: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let set = Rc::new(set);
    let commit = Rc::new(commit);
    let commit_outside = commit.clone();
    // The stop the knob is on, for the arrow keys.
    let at = (fraction.clamp(0., 1.) * steps as f32).round() as usize;
    let (set_by_key, commit_by_key) = (set.clone(), commit.clone());

    let fill = width * fraction.clamp(0., 1.);
    let knob_left = (fill - 6.).clamp(0., width - 12.);

    // Invisible columns on top of the bar: each one knows the stop it stands for.
    let hit_areas = (0..=steps).map(|step| {
        let on_down = set.clone();
        let on_drag = set.clone();
        div()
            .id((id, instance * 64 + step))
            .h_full()
            .flex_1()
            .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| on_down(step, window, cx))
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    on_drag(step, window, cx);
                }
            })
    });

    div()
        .id((id, 10_000 + instance))
        .keyboard()
        .rounded_md()
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let step = match event.keystroke.key.as_str() {
                "left" => at.saturating_sub(1),
                "right" => (at + 1).min(steps),
                _ => return,
            };
            set_by_key(step, window, cx);
            commit_by_key(window, cx);
            cx.stop_propagation();
        })
        .relative()
        .w(px(width))
        .h(px(20.))
        .flex_none()
        .cursor_pointer()
        .child(div().absolute().top(px(8.)).left_0().w_full().h(px(4.)).rounded_full().bg(rgb(theme::raised())))
        .child(div().absolute().top(px(8.)).left_0().w(px(fill)).h(px(4.)).rounded_full().bg(rgb(theme::accent())))
        .child(div().absolute().top(px(4.)).left(px(knob_left)).size(px(12.)).rounded_full().bg(rgb(theme::fg())))
        .child(div().absolute().top_0().left_0().size_full().flex().children(hit_areas))
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| commit(window, cx))
        .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| commit_outside(window, cx))
}
