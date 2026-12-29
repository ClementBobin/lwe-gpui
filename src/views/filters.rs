//! The filter panel and the sort menu, shared by the Installed and Workshop screens.

use crate::ui::keyboard::Keyboard as _;
use gpui::{ClickEvent, Context, Div, Stateful, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{Popup, Shell},
    theme,
    types::{FilterGroup, Filters, Page},
    ui::{color_dot, icon, icon_button, pill, popup_item, popup_label, popup_rule, tooltip},
};

/// One choice of a filter category.
pub struct FilterOption {
    /// What is stored in `Filters` (see there for the format).
    pub key: String,
    pub label: String,
    /// A colored dot before the label (compatibility).
    pub dot: Option<u32>,
}

/// One category of the filter menu.
pub struct FilterSection {
    pub title: &'static str,
    pub group: FilterGroup,
    pub options: Vec<FilterOption>,
}

impl Shell {
    /// The filters of the screen that is showing.
    pub(crate) fn current_filters(&self) -> &Filters {
        match (self.page, &self.draft) {
            (Page::Workshop, _) => &self.workshop.filters,
            (Page::Playlists, Some(draft)) => &draft.filters,
            _ => &self.filters,
        }
    }

    fn current_filters_mut(&mut self) -> &mut Filters {
        match (self.page, &mut self.draft) {
            (Page::Workshop, _) => &mut self.workshop.filters,
            (Page::Playlists, Some(draft)) => &mut draft.filters,
            _ => &mut self.filters,
        }
    }

    /// The Workshop asks Steam again when its filters change; Installed just redraws.
    fn filters_changed(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Workshop {
            self.fetch_workshop(cx);
        } else {
            cx.notify();
        }
    }

    /// The funnel button. It shows how many filters are on, and opens the panel.
    pub(crate) fn filter_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let count = self.current_filters().count();
        let on = self.filters_open || count > 0;
        let color = if on { theme::accent() } else { theme::fg() };
        icon_button("filters-pill", "sliders")
            .when(count > 0, |button| button.w_auto().px_2().gap_1().child(div().text_color(rgb(color)).child(count.to_string())))
            .border_1()
            .border_color(rgb(if on { theme::accent() } else { theme::line() }))
            .bg(rgb(if on { theme::accent_soft() } else { theme::card() }))
            .tooltip(tooltip("Filters"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.filters_open = !this.filters_open;
                this.popup = None;
                cx.notify();
            }))
    }

    /// Every category side by side as chips, under the toolbar.
    pub(crate) fn filter_panel(&self, sections: Vec<FilterSection>, max_height: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let filters = self.current_filters();
        let groups = sections.into_iter().enumerate().map(|(section_index, section)| {
            let group = section.group;
            let selected = filters.set(group).len();
            let chips = section.options.into_iter().enumerate().map(|(option_index, option)| {
                let on = filters.set(group).contains(&option.key);
                let key = option.key;
                div()
                    .id(("filter-option", (section_index << 16) | option_index))
                    .keyboard()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .px_3()
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if on { theme::accent() } else { theme::line() }))
                    .when(on, |chip| chip.bg(rgb(theme::accent_soft())))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .children(option.dot.map(color_dot))
                    .children(on.then(|| icon("check", 12., theme::accent())))
                    .child(option.label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.current_filters_mut().toggle(group, &key);
                        this.filters_changed(cx);
                    }))
            });
            let title = if selected > 0 {
                format!("{} - {selected} selected", section.title)
            } else {
                section.title.to_string()
            };
            div()
                .flex()
                .flex_col()
                .gap_1()
                // Tags are by far the longest list.
                .max_w(px(if group == FilterGroup::Tags { 420. } else { 260. }))
                .child(div().text_xs().text_color(rgb(theme::muted())).child(title))
                .child(div().flex().flex_wrap().gap_1().children(chips))
        });
        let clear = div()
            .id("filters-clear")
            .keyboard()
            .flex()
            .items_center()
            .self_end()
            .gap_2()
            .h(px(30.))
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .text_color(rgb(theme::accent()))
            .hover(|style| style.bg(rgb(theme::raised())))
            .child(icon("x", 13., theme::accent()))
            .child("Clear all")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.current_filters_mut().clear();
                this.filters_changed(cx);
            }));

        div()
            .id("filters-panel")
            .flex()
            .flex_wrap()
            .flex_none()
            .gap_5()
            .px_4()
            .py_3()
            .max_h(px(max_height))
            .overflow_y_scroll()
            .rounded_xl()
            .bg(rgb(theme::card()))
            .border_1()
            .border_color(rgb(theme::line()))
            .children(groups)
            .child(clear)
    }

    /// The sort button and its menu. `choices` are the sort orders and `current` the one in use;
    /// `pick` applies choice `i`. With `descending` the menu ends with an Ascending / Descending
    /// switch that flips `sort_desc`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sort_menu(
        &self,
        label: &'static str,
        arrow: &'static str,
        choices: Vec<&'static str>,
        current: usize,
        descending: Option<bool>,
        pick: fn(&mut Shell, usize, &mut Context<Shell>),
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.popup == Some(Popup::Sort);
        let button = pill("sort-pill", arrow, label, true, open).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.popup = if this.popup == Some(Popup::Sort) { None } else { Some(Popup::Sort) };
            cx.notify();
        }));

        let panel = open.then(|| {
            let items: Vec<Stateful<Div>> = choices
                .iter()
                .enumerate()
                .map(|(i, choice)| {
                    popup_item(("sort-option", i), i == current, div().child(*choice)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            pick(this, i, cx);
                            this.popup = None;
                            cx.notify();
                        },
                    ))
                })
                .collect();
            let direction = descending.map(|desc| {
                popup_item(
                    "sort-direction",
                    false,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon("arrow-up-down", 14., theme::muted()))
                        .child(if desc { "Descending" } else { "Ascending" }),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    match (this.page, this.draft.as_mut()) {
                        (Page::Playlists, Some(draft)) => draft.sort_desc = !draft.sort_desc,
                        _ => this.sort_desc = !this.sort_desc,
                    }
                    cx.notify();
                }))
            });
            deferred(
                div()
                    .id("sort-panel")
                    .track_focus(&self.popup_focus)
                    .tab_group()
                    .absolute()
                    .top_10()
                    .right_0()
                    .w(px(200.))
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded_xl()
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
                    .child(div().h(px(28.)).flex().items_center().px_3().child(popup_label("SORT BY")))
                    .child(popup_rule())
                    .children(items)
                    .children(direction.is_some().then(popup_rule))
                    .children(direction),
            )
            .with_priority(2)
        });

        div().relative().child(button).children(panel)
    }
}
