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
        .bg(rgb(theme::accent()))
        .text_color(rgb(theme::accent_fg()))
        .hover(|style| style.bg(rgb(theme::accent_hover())))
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
            .child(icon("monitor", 15., theme::accent_fg()))
            .child("Apply")
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, Screens::Current);
                cx.notify();
            }));
        let chevron = face((chevron_id, number)).w(px(32.)).child(icon("chevron-down", 15., theme::accent_fg())).on_click(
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
                        div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child(display.name.clone()),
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
                div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child("All displays"),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, Screens::All);
                cx.notify();
            }));
            let startup = popup_item(
                ("apply-startup", number),
                false,
                div().flex().items_center().gap_2().child(icon("power", 14., theme::muted())).child("Start with this at launch"),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_startup_choice(target);
                this.popup = None;
                cx.notify();
            }));
            // Only a wallpaper can be stretched, and only over two or more monitors.
            let stretch: Vec<Stateful<Div>> = if matches!(target, ApplyTarget::Wallpaper(_)) && self.displays.len() >= 2 {
                let line = |id: (&'static str, usize), label: String| {
                    popup_item(
                        id,
                        false,
                        div().flex().items_center().gap_2().child(icon("monitor", 14., theme::muted())).child(div().truncate().child(label)),
                    )
                };
                let mut items = vec![line(("apply-stretch", number), "Stretch across all".into()).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.run_apply(target, Screens::Stretched);
                        cx.notify();
                    },
                ))];
                items.extend(self.settings.display_groups.iter().enumerate().map(|(g, group)| {
                    line(("apply-group", g), format!("Stretch: {}", group.label())).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.run_apply(target, Screens::Group(g));
                            cx.notify();
                        },
                    ))
                }));
                items
            } else {
                Vec::new()
            };
            deferred(
                div()
                    .id((popup_id, number))
                    .absolute()
                    .top_10()
                    .right_0()
                    .w(px(230.))
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded_lg()
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .children(items)
                    .child(popup_rule())
                    .child(all)
                    .children(stretch)
                    .child(popup_rule())
                    .child(startup),
            )
            .with_priority(2)
        });

        div().relative().flex().gap_1().child(main).child(chevron).children(list)
    }
}
