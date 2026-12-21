use gpui::{ClickEvent, Context, Div, ElementId, Stateful, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Popup, Screens, Shell},
    theme,
    ui::{icon, popup_item, popup_rule},
};

/// A blue button face, used for both halves of the Apply button.
fn face(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_lg()
        .cursor_pointer()
<<<<<<< HEAD
        .bg(rgb(theme::ACCENT))
        .text_color(rgb(theme::ACCENT_FG))
        .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)))
=======
        .bg(rgb(theme::accent()))
        .text_color(rgb(theme::accent_fg()))
        .hover(|style| style.bg(rgb(theme::accent_hover())))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
}

impl Shell {
    /// The Apply button with its chevron. The main button applies to the current monitor; the
    /// chevron opens a list of the monitors and "All displays". Used for wallpapers (Installed
    /// details, Workshop details) and for playlists. Add `.flex_1()` to let it fill a row.
    pub(crate) fn apply_button(&self, target: ApplyTarget, cx: &mut Context<Self>) -> Div {
        let (number, main_id, chevron_id, popup_id, item_id, all_id) = match target {
            ApplyTarget::Wallpaper(i) => (i, "apply", "apply-menu", "apply-popup", "apply-to", "apply-to-all"),
            ApplyTarget::Playlist(i) => {
                (i, "playlist-apply", "playlist-apply-menu", "playlist-apply-popup", "playlist-apply-to", "playlist-apply-to-all")
            }
        };
        let open = self.popup == Some(Popup::Apply(target));

        let main = face((main_id, number))
            .flex_1()
            .px_4()
<<<<<<< HEAD
            .child(icon("monitor", 15., theme::ACCENT_FG))
=======
            .child(icon("monitor", 15., theme::accent_fg()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
            .child("Apply")
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, Screens::Current);
                cx.notify();
            }));
<<<<<<< HEAD
        let chevron = face((chevron_id, number)).w(px(32.)).child(icon("chevron-down", 15., theme::ACCENT_FG)).on_click(
=======
        let chevron = face((chevron_id, number)).w(px(32.)).child(icon("chevron-down", 15., theme::accent_fg())).on_click(
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.menu = None;
                this.popup = if this.popup == Some(Popup::Apply(target)) { None } else { Some(Popup::Apply(target)) };
                cx.notify();
            }),
        );

        let list = open.then(|| {
            let items: Vec<Stateful<Div>> = self
                .displays
                .iter()
                .enumerate()
                .map(|(i, display)| {
                    popup_item(
                        (item_id, i),
                        false,
<<<<<<< HEAD
                        div().flex().items_center().gap_2().child(icon("monitor", 14., theme::MUTED)).child(display.name.clone()),
=======
                        div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child(display.name.clone()),
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.run_apply(target, Screens::One(i));
                        cx.notify();
                    }))
                })
                .collect();
            let all = popup_item(
                (all_id, number),
                false,
<<<<<<< HEAD
                div().flex().items_center().gap_2().child(icon("monitor", 14., theme::MUTED)).child("All displays"),
=======
                div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child("All displays"),
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, Screens::All);
                cx.notify();
            }));
            deferred(
                div()
                    .id((popup_id, number))
                    .absolute()
                    .top_10()
                    .right_0()
                    .w(px(190.))
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded_lg()
<<<<<<< HEAD
                    .bg(rgb(theme::CARD))
                    .border_1()
                    .border_color(rgb(theme::LINE))
=======
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                    .children(items)
                    .child(popup_rule())
                    .child(all),
            )
            .with_priority(2)
        });

        div().relative().flex().gap_1().child(main).child(chevron).children(list)
    }
}
