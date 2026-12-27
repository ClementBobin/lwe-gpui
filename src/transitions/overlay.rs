//! The overlay window: a layer-shell surface on one monitor, on the `bottom` layer. That is
//! above the renderer (which playlists with transitions put on `background`) and below every
//! normal window.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AsyncApp, Bounds, Context, ObjectFit, RenderImage, StyledImage, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, black, div, img,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, prelude::*, px,
};

use super::{Transition, ease};

pub(super) struct Overlay {
    still: Arc<RenderImage>,
    transition: Transition,
    /// When the animation began and how long it takes; `None` while the still just covers.
    animation: Option<(Instant, Duration)>,
}

impl Overlay {
    pub(super) fn start(&mut self, duration: Duration, cx: &mut Context<Self>) {
        self.animation = Some((Instant::now(), duration));
        cx.notify();
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Clicks go through to the desktop.
        window.set_input_region(Some(&[]));
        let progress = self.animation.map_or(0., |(since, duration)| {
            (since.elapsed().as_secs_f32() / duration.as_secs_f32().max(0.001)).min(1.)
        });
        if self.animation.is_some() && progress < 1. {
            window.request_animation_frame();
        }
        let size = window.viewport_size();
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let frame = self.transition.frame(ease(progress));
        let pieces = frame.pieces.into_iter().map(|piece| {
            // Whole pixels, so neighbouring strips neither overlap nor leave a gap.
            let left = (piece.clip.x * width).round();
            let top = (piece.clip.y * height).round();
            let right = ((piece.clip.x + piece.clip.w) * width).round();
            let bottom = ((piece.clip.y + piece.clip.h) * height).round();
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(right - left))
                .h(px(bottom - top))
                .overflow_hidden()
                .opacity(piece.opacity)
                .child(
                    img(self.still.clone())
                        .absolute()
                        .left(px(piece.shift.0 * width - left))
                        .top(px(piece.shift.1 * height - top))
                        .w(px(width))
                        .h(px(height))
                        .object_fit(ObjectFit::Fill),
                )
        });
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .children(pieces)
            .children((frame.black > 0.).then(|| div().absolute().top_0().left_0().size_full().bg(black()).opacity(frame.black)))
    }
}

/// Covers the monitor called `monitor` with `still`. `None` when that monitor is unknown to
/// the toolkit or the compositor has no layer shell.
pub(super) async fn open(
    monitor: &str,
    still: Arc<RenderImage>,
    transition: Transition,
    cx: &mut AsyncApp,
) -> Option<WindowHandle<Overlay>> {
    // GPUI identifies a Wayland output by a UUID made from its connector name.
    let wanted = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_DNS, monitor.as_bytes());
    let (options, view_still) = cx.update(|cx| {
        let display = cx.displays().into_iter().find(|display| display.uuid().ok() == Some(wanted))?;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(0.), px(0.)), size: display.bounds().size })),
            titlebar: None,
            focus: false,
            display_id: Some(display.id()),
            window_background: WindowBackgroundAppearance::Transparent,
            kind: WindowKind::LayerShell(LayerShellOptions {
                namespace: "lwe-gpui-transition".into(),
                layer: Layer::Bottom,
                anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                // Cover the areas panels reserve too, like the wallpaper does.
                exclusive_zone: Some(px(-1.)),
                keyboard_interactivity: KeyboardInteractivity::None,
                ..Default::default()
            }),
            ..Default::default()
        };
        Some((options, still))
    })?;
    let opened = cx.update(|cx| {
        cx.open_window(options, move |_, cx| cx.new(|_| Overlay { still: view_still, transition, animation: None }))
    });
    opened.await.ok()
}
