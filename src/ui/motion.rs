//! Every animation of the interface. (Wallpaper transitions live in `transitions/`.)
//!
//! Full plays movement and fades (150 to 300 ms unless a theme file changes it), Reduced only short fades, Off nothing.

use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};

use gpui::{Animation, AnimationExt as _, AnyElement, Div, ElementId, IntoElement, Styled, Window, div, prelude::*, px, rgb};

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

/// `share` of the theme's duration (200 ms unless a theme says otherwise).
fn timed(share: f32) -> Animation {
    Animation::new(duration(share)).with_easing(ease_out)
}

fn duration(share: f32) -> Duration {
    // Never zero: a zero-length animation has no progress to report.
    Duration::from_millis(((theme::custom().animation.duration_ms as f32 * share) as u64).max(1))
}

/// Fades in. Safe on absolutely positioned elements.
pub fn fade<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>) -> AnyElement {
    match level() {
        MotionLevel::Off => element.into_any_element(),
        _ => {
            // Reduced stays short whatever the theme says.
            let share = if full() { 0.75 } else { (150. / theme::custom().animation.duration_ms.max(1) as f32).min(0.75) };
            element.with_animation(id, timed(share), |element, t| element.opacity(t)).into_any_element()
        }
    }
}

/// A new page or block: fades in and, under Full, rises a little. Not for absolute elements.
pub fn enter<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>) -> AnyElement {
    if !full() {
        return fade(element, id);
    }
    let rise = theme::custom().animation.card_rise_px;
    element
        .with_animation(id, timed(1.), move |element, t| element.relative().top(px(rise * (1. - t))).opacity(t))
        .into_any_element()
}

/// How far a drawer is out: 0 is gone, 1 is fully in. It is timed here rather than with `with_animation`
/// so the panel keeps the same element ids while it leaves, and with them its scroll position.
#[derive(Default)]
pub struct Slide {
    open: bool,
    from: f32,
    since: Option<Instant>,
}

impl Slide {
    /// Where the drawer is at `now`, heading for `open`, and whether it is still on its way.
    /// Turning round half way carries on from where it was.
    pub fn step(&mut self, open: bool, now: Instant, enter: Duration, exit: Duration) -> (f32, bool) {
        if open != self.open {
            self.from = self.at(now, enter, exit).0;
            self.open = open;
            self.since = Some(now);
        }
        self.at(now, enter, exit)
    }

    fn at(&self, now: Instant, enter: Duration, exit: Duration) -> (f32, bool) {
        let target = if self.open { 1. } else { 0. };
        let Some(since) = self.since else { return (target, false) };
        let length = if self.open { enter } else { exit };
        let t = (now.saturating_duration_since(since).as_secs_f32() / length.as_secs_f32().max(0.001)).min(1.);
        // Arrives gently, leaves gathering speed.
        let eased = if self.open { ease_out(t) } else { t.powi(3) };
        (self.from + (target - self.from) * eased, t < 1.)
    }
}

/// Slides a drawer, pinned to the right edge (`right_0`), in or out. `None` once there is nothing left to draw.
pub fn drawer(element: Div, slide: &mut Slide, open: bool, width: f32, window: &mut Window) -> Option<Div> {
    let (enter, exit) = match level() {
        MotionLevel::Full => (duration(1.5), duration(1.)),
        MotionLevel::Reduced => {
            let short = duration(0.75).min(Duration::from_millis(150));
            (short, short)
        }
        MotionLevel::Off => (Duration::ZERO, Duration::ZERO),
    };
    let (shown, moving) = slide.step(open, Instant::now(), enter, exit);
    // With motion off there is no frame to wait for.
    let (shown, moving) = if level() == MotionLevel::Off { (if open { 1. } else { 0. }, false) } else { (shown, moving) };
    if moving {
        window.request_animation_frame();
    } else if !open {
        return None;
    }
    Some(if full() { element.right(px(-width * (1. - shown))) } else { element.opacity(shown) })
}

/// A wallpaper card arriving with its page, each a little after the one before it.
/// The card must already be `relative`.
pub fn stagger<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>, index: usize, opacity: f32) -> AnyElement {
    let motion = theme::custom().animation;
    let each = motion.duration_ms.max(1) as f32;
    let delay = index.min(12) as f32 * each / 8.;
    let total = delay + each;
    element
        .with_animation(id, Animation::new(Duration::from_millis(total as u64)), move |element, t| {
            let t = ease_out(((t * total - delay) / each).clamp(0., 1.));
            element.top(px(motion.card_rise_px * (1. - t))).opacity(opacity * t)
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
    element.with_animation(id, timed(1.), move |element, t| place(element, from + (to - from) * t)).into_any_element()
}

/// Three small bars that dance while something plays. Still under Reduced and Off.
pub fn equalizer() -> Div {
    div().flex().items_end().gap(px(2.)).h(px(14.)).flex_none().children((0..3).map(|i| {
        let bar = div().w(px(3.)).rounded_sm().bg(rgb(theme::accent()));
        if !full() || !theme::custom().animation.equalizer {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_slides_out_and_turns_round_where_it_is() {
        let (start, long) = (Instant::now(), Duration::from_millis(200));
        let after = |ms| start + Duration::from_millis(ms);
        let mut slide = Slide::default();
        assert_eq!(slide.step(false, start, long, long), (0., false));
        assert_eq!(slide.step(true, start, long, long), (0., true));
        assert_eq!(slide.step(true, after(200), long, long), (1., false));
        assert_eq!(slide.step(false, after(300), long, long), (1., true));
        let (half, moving) = slide.step(false, after(400), long, long);
        assert!(moving && half > 0. && half < 1.);
        // Reopened while leaving: no jump.
        assert_eq!(slide.step(true, after(400), long, long).0, half);
        assert_eq!(slide.step(false, after(400), long, long).0, half);
        assert_eq!(slide.step(false, after(600), long, long), (0., false));
    }
}
