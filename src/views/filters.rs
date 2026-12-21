//! The filter menu and the sort menu, shared by the Installed and Workshop screens.

use gpui::{ClickEvent, Context, Div, Stateful, deferred, div, prelude::*, px, rgb};

use crate::{
    app::{Popup, Shell},
    theme,
    types::{FilterGroup, Filters, Page},
    ui::{color_dot, icon, pill, popup_item, popup_label, popup_rule},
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

/// Rows shown at once in a category before it scrolls.
const VISIBLE_ROWS: f32 = 4.;
const ROW: f32 = 28.;

impl Shell {
    /// The filters of the screen that is showing.
    pub(crate) fn current_filters(&self) -> &Filters {
        if self.page == Page::Workshop { &self.workshop.filters } else { &self.filters }
    }

    fn current_filters_mut(&mut self) -> &mut Filters {
        if self.page == Page::Workshop { &mut self.workshop.filters } else { &mut self.filters }
    }

    /// The Workshop asks Steam again when its filters change; Installed just redraws.
    fn filters_changed(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Workshop {
            self.fetch_workshop(cx);
        } else {
            cx.notify();
        }
    }

    /// The "N Filters" button and its menu. `max_height` is the room below the button.
    pub(crate) fn filter_menu(&self, sections: Vec<FilterSection>, max_height: f32, cx: &mut Context<Self>) -> Div {
        let filters = self.current_filters();
        let count = filters.count();
        let open = self.popup == Some(Popup::Filters);
        let label = if count == 0 { "Filters".to_string() } else { format!("{count} Filters") };
        let button = pill("filters-pill", "sliders", label, true, open || count > 0).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.popup = if this.popup == Some(Popup::Filters) { None } else { Some(Popup::Filters) };
                cx.notify();
            },
        ));

        let panel = open.then(|| {
            let header = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .h(px(36.))
                .px_3()
                .child(popup_label("FILTERS"))
                .child(
                    div()
                        .id("filters-clear")
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_0p5()
                        .rounded_md()
                        .cursor_pointer()
                        .text_xs()
<<<<<<< HEAD
                        .hover(|style| style.bg(rgb(theme::RAISED)))
                        .child(icon("x", 12., theme::FG))
=======
                        .hover(|style| style.bg(rgb(theme::raised())))
                        .child(icon("x", 12., theme::fg()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                        .child("Clear All")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.current_filters_mut().clear();
                            this.filters_changed(cx);
                        })),
                );

            let blocks = sections.into_iter().enumerate().map(|(section_index, section)| {
                let group = section.group;
                let selected = filters.set(group).len();
                let rows = section.options.into_iter().enumerate().map(|(option_index, option)| {
                    let on = filters.set(group).contains(&option.key);
                    let key = option.key;
                    popup_item(
                        ("filter-option", (section_index << 16) | option_index),
                        on,
                        div().flex().items_center().gap_2().children(option.dot.map(color_dot)).child(option.label),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.current_filters_mut().toggle(group, &key);
                        this.filters_changed(cx);
                    }))
                });
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .border_t_1()
<<<<<<< HEAD
                    .border_color(rgb(theme::LINE))
=======
                    .border_color(rgb(theme::line()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                    .pb_1()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .h(px(30.))
                            .px_3()
                            .child(popup_label(section.title))
                            .children((selected > 0).then(|| popup_label(format!("{selected} SELECTED")))),
                    )
                    .child(
                        div()
                            .id(("filter-list", section_index))
                            .flex()
                            .flex_col()
                            .px_1()
                            .max_h(px(VISIBLE_ROWS * ROW))
                            .overflow_y_scroll()
                            .children(rows),
                    )
            });

            deferred(
                div()
                    .id("filters-panel")
                    .absolute()
                    .top_10()
                    .right_0()
                    .w(px(240.))
                    .max_h(px(max_height.max(240.)))
                    .overflow_y_scroll()
                    .occlude()
                    .flex()
                    .flex_col()
                    .rounded_xl()
<<<<<<< HEAD
                    .bg(rgb(theme::CARD))
                    .border_1()
                    .border_color(rgb(theme::LINE))
=======
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                    .child(header)
                    .children(blocks),
            )
            .with_priority(2)
        });

        div().relative().child(button).children(panel)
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
<<<<<<< HEAD
                        .child(icon("arrow-up-down", 14., theme::MUTED))
=======
                        .child(icon("arrow-up-down", 14., theme::muted()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
                        .child(if desc { "Descending" } else { "Ascending" }),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.sort_desc = !this.sort_desc;
                    cx.notify();
                }))
            });
            deferred(
                div()
                    .id("sort-panel")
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
<<<<<<< HEAD
                    .bg(rgb(theme::CARD))
                    .border_1()
                    .border_color(rgb(theme::LINE))
=======
                    .bg(rgb(theme::card()))
                    .border_1()
                    .border_color(rgb(theme::line()))
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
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
