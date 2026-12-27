//! Every animation of the interface. (Wallpaper transitions live in `transitions/`.)
//!
//! Full plays movement and fades of 150 to 300 ms, Reduced only short fades, Off nothing.

use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};

use gpui::{Animation, AnimationExt as _, AnyElement, Div, ElementId, IntoElement, Styled, div, prelude::*, px, rgb};

use crate::{theme, types::MotionLevel};

/// Set once per frame by the root view, like the palette.
static LEVEL: AtomicU8 = AtomicU8::new(0);

pub fn set_level(level: MotionLevel) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn level() -> MotionLevel {
    match LEVEL.load(Ordering::Relaxed) {
        0 => MotionLevel::Full,
        1 => MotionLevel::Reduced,
        _ => MotionLevel::Off,
    }
}

pub fn full() -> bool {
    level() == MotionLevel::Full
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

fn timed(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out)
}

/// Fades in. Safe on absolutely positioned elements.
pub fn fade<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>) -> AnyElement {
    match level() {
        MotionLevel::Off => element.into_any_element(),
        _ => element.with_animation(id, timed(150), |element, t| element.opacity(t)).into_any_element(),
    }
}

/// A new page or block: fades in and, under Full, rises 8 px. Not for absolute elements.
pub fn enter<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>) -> AnyElement {
    if !full() {
        return fade(element, id);
    }
    element
        .with_animation(id, timed(200), |element, t| element.relative().top(px(8. * (1. - t))).opacity(t))
        .into_any_element()
}

/// A drawer coming in from the right edge it is pinned to (`right_0`).
pub fn slide_from_right<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>, width: f32) -> AnyElement {
    if !full() {
        return fade(element, id);
    }
    element.with_animation(id, timed(300), move |element, t| element.right(px(-width * (1. - t)))).into_any_element()
}

/// A wallpaper card arriving with its page, each a little after the one before it.
/// The card must already be `relative`.
pub fn stagger<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>, index: usize, opacity: f32) -> AnyElement {
    let delay = index.min(12) as f32 * 25.;
    let total = delay + 200.;
    element
        .with_animation(id, Animation::new(Duration::from_millis(total as u64)), move |element, t| {
            let t = ease_out(((t * total - delay) / 200.).clamp(0., 1.));
            element.top(px(8. * (1. - t))).opacity(opacity * t)
        })
        .into_any_element()
}

/// Moves a selection marker from position `from` to `to` (pixels). `place` puts it there.
pub fn glide<E: IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    from: f32,
    to: f32,
    place: fn(E, f32) -> E,
) -> AnyElement {
    if !full() {
        return place(element, to).into_any_element();
    }
    element.with_animation(id, timed(200), move |element, t| place(element, from + (to - from) * t)).into_any_element()
}

/// Three small bars that dance while something plays. Still under Reduced and Off.
pub fn equalizer() -> Div {
    div().flex().items_end().gap(px(2.)).h(px(14.)).flex_none().children((0..3).map(|i| {
        let bar = div().w(px(3.)).rounded_sm().bg(rgb(theme::accent()));
        if !full() {
            return bar.h(px([8., 14., 10.][i])).into_any_element();
        }
        // A low frame rate: a wallpaper app should cost next to nothing while idle.
        bar.with_animation(
            ("equalizer", i),
            Animation::new(Duration::from_millis([900, 700, 1100][i])).repeat().with_max_fps(20.),
            |bar, t| bar.h(px(4. + 10. * (t * std::f32::consts::PI).sin())),
        )
        .into_any_element()
    }))
}
