use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Screens, Shell},
    theme,
    ui::icon,
};

impl Shell {
    /// The Apply button: applies to the current monitor (the one picked on the Displays page).
    /// Cloning to all displays, stretching and groups are on the Displays page. Used for
    /// wallpapers (Installed details, Workshop details) and for playlists. Add `.flex_1()` to
    /// let it fill a row.
    pub(crate) fn apply_button(&self, target: ApplyTarget, cx: &mut Context<Self>) -> Div {
        let (number, id) = match target {
            ApplyTarget::Wallpaper(i) => (i, "apply"),
            ApplyTarget::Playlist(i) => (i, "playlist-apply"),
        };
        div().flex().child(
            div()
                .id((id, number))
                .keyboard()
                .flex_1()
                .h(px(32.))
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .rounded_lg()
                .cursor_pointer()
                .bg(rgb(theme::accent()))
                .text_color(rgb(theme::accent_fg()))
                .hover(|style| style.bg(rgb(theme::accent_hover())))
                .child(icon("monitor", 15., theme::accent_fg()))
                .child("Apply")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.run_apply(target, Screens::Current);
                    cx.notify();
                })),
        )
    }
}
