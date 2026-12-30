use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, Stateful, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{ApplyTarget, Popup, Screens, Shell},
    theme,
    types::Page,
    ui::{icon, menu_panel, popup_item, tooltip},
};

impl Shell {
    /// The Apply button: applies to the target monitor, and its chevron picks another place. Used for wallpapers (Installed and Workshop details) and for
    /// playlists. Add `.flex_1()` to let it fill a row.
    pub(crate) fn apply_button(&self, target: ApplyTarget, cx: &mut Context<Self>) -> Div {
        let (number, id, more) = match target {
            ApplyTarget::Wallpaper(i) => (i, "apply", "apply-more"),
            ApplyTarget::Playlist(i) => (i, "playlist-apply", "playlist-apply-more"),
        };
        // One control in two halves: Apply, and a chevron that picks where.
        let half = |name: &'static str| {
            div()
                .id((name, number))
                .keyboard()
                .h(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(rgb(theme::accent()))
                .text_color(rgb(theme::accent_fg()))
                .hover(|style| style.bg(rgb(theme::accent_hover())))
        };
        let open = self.popup == Some(Popup::ApplyTo(target));
        let main = half(id)
            .flex_1()
            .px_4()
            .gap_2()
            .rounded_l_lg()
            .child(icon("monitor", 15., theme::accent_fg()))
            .child("Apply")
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.run_apply(target, Screens::Current);
                cx.notify();
            }));
        let chevron = half(more)
            .w(px(34.))
            .flex_none()
            .rounded_r_lg()
            .border_l_1()
            .border_color(rgb(theme::accent_fg()))
            .child(icon(if open { "chevron-up" } else { "chevron-down" }, 15., theme::accent_fg()))
            // No bubble over the open list.
            .when(!open, |half| half.tooltip(tooltip("Choose where to apply")))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.popup = if open { None } else { Some(Popup::ApplyTo(target)) };
                cx.notify();
            }));
        let list = open.then(|| self.apply_to_menu(target, cx));
        div().relative().flex().child(main).child(chevron).children(list.map(|list| deferred(list).with_priority(2)))
    }

    /// Every place an Apply can go. The tick is where the main button goes; picking a line applies there.
    fn apply_to_menu(&self, target: ApplyTarget, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut places: Vec<(String, Screens)> =
            self.displays.iter().enumerate().map(|(i, d)| (d.name.clone(), Screens::One(i))).collect();
        if self.displays.len() >= 2 {
            places.push(("Clone to all displays".into(), Screens::All));
            places.push(("Stretch across all".into(), Screens::Stretched));
            for (g, group) in self.settings.display_groups.iter().enumerate() {
                places.push((format!("Stretch: {}", group.label()), Screens::Group(g)));
            }
        }
        let main = Screens::One(self.target);
        let items: Vec<Stateful<Div>> = places
            .into_iter()
            .enumerate()
            .map(|(k, (label, screens))| {
                popup_item(("apply-to", k), screens == main, div().min_w_0().truncate().child(label)).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.run_apply(target, screens);
                        cx.notify();
                    },
                ))
            })
            .collect();
        // On Playlists the button sits at the left of the page, so the list opens to the right.
        let list = menu_panel("apply-to-list", &self.popup_focus, 230.).children(items);
        if self.page == Page::Playlists { list.left_0() } else { list }
    }

    /// The power button: the app starts with this wallpaper or playlist from now on.
    /// Outlined while it is the one.
    pub(crate) fn startup_button(&self, target: ApplyTarget, cx: &mut Context<Self>) -> Stateful<Div> {
        let (id, number) = match target {
            ApplyTarget::Wallpaper(i) => ("apply-at-start", i),
            ApplyTarget::Playlist(i) => ("playlist-at-start", i),
        };
        let chosen = self.is_startup_choice(target);
        let tip = match (chosen, target) {
            (false, _) => "Apply at startup",
            (true, ApplyTarget::Wallpaper(_)) => "The app starts with this wallpaper",
            (true, ApplyTarget::Playlist(_)) => "The app starts with this playlist",
        };
        div()
            .id((id, number))
            .keyboard()
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.))
            .w(px(40.))
            .rounded_lg()
            .border_1()
            .border_color(rgb(if chosen { theme::accent() } else { theme::line() }))
            .when(chosen, |button| button.bg(rgb(theme::accent_soft())))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon("power", 16., theme::fg()))
            .tooltip(tooltip(tip))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.set_startup_choice(target);
                cx.notify();
            }))
    }
}
