use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyDownEvent, Stateful, Window, div, hsla, prelude::*, px, rgb,
    uniform_list,
};

use crate::{
    app::{ApplyTarget, Shell},
    system::workshop,
    theme,
    types::{
        AgeRating, FilterGroup, KINDS, WORKSHOP_RESOLUTIONS, WORKSHOP_TAGS, WorkshopSort, kind_label, normalize,
    },
<<<<<<< HEAD
    ui::{button, edit_text, fact, heading, picture, text_field},
=======
    ui::{button, close_button, edit_text, fact, heading, picture, text_field},
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
    views::filters::{FilterOption, FilterSection},
};

impl Shell {
    /// The categories of the Workshop filter menu: Steam's own tag lists.
    fn workshop_filter_sections(&self) -> Vec<FilterSection> {
        vec![
            FilterSection {
                title: "TAGS",
                group: FilterGroup::Tags,
                options: WORKSHOP_TAGS
                    .iter()
                    .map(|tag| FilterOption { key: tag.to_lowercase(), label: tag.to_string(), dot: None })
                    .collect(),
            },
            FilterSection {
                title: "RESOLUTION",
                group: FilterGroup::Resolution,
                options: WORKSHOP_RESOLUTIONS
                    .iter()
                    .map(|tag| FilterOption { key: normalize(tag), label: tag.to_string(), dot: None })
                    .collect(),
            },
            FilterSection {
                title: "AGE RATING",
                group: FilterGroup::Rating,
                options: AgeRating::ALL
                    .iter()
                    .map(|rating| FilterOption { key: rating.key(), label: rating.label().to_string(), dot: None })
                    .collect(),
            },
            FilterSection {
                title: "TYPE",
                group: FilterGroup::Kind,
                options: KINDS
                    .iter()
                    .map(|kind| FilterOption { key: kind.to_string(), label: kind_label(kind), dot: None })
                    .collect(),
            },
        ]
    }

    fn workshop_card(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = &self.workshop.items[index];
        let selected = self.workshop.selected == Some(index);
        div()
            .id(("workshop-card", index))
            .size(px(theme::CELL))
            .flex_none()
            .relative()
            .rounded_lg()
            .overflow_hidden()
            .border_2()
            .border_color(rgb(if selected { theme::fg() } else { theme::bg() }))
            .cursor_pointer()
            .child(picture(item.preview.as_deref(), index))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .px_2()
                    .py_1()
                    .bg(hsla(0., 0., 0., 0.65))
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(item.title.clone()),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.workshop.selected = Some(index);
                this.workshop.notice = None;
                cx.notify();
            }))
    }

    fn workshop_details(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = self.workshop.items[index].clone();
        let installed = self.library.iter().any(|w| w.key() == item.id);
        let downloading = self.workshop.downloading.as_deref() == Some(item.id.as_str());
        let description: String = item.description.chars().take(300).collect();

        // Once downloaded, the wallpaper can be applied from here, to one monitor or all.
        let installed_at = self.library.iter().position(|w| w.key() == item.id);
        let apply = installed_at.map(|library_index| self.apply_button(ApplyTarget::Wallpaper(library_index), cx));

        let open_id = item.id.clone();
        let open = button("open-in-steam", if installed { "Installed" } else { "Open in Steam" }, !installed)
            .justify_center()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.workshop.notice = Some(match workshop::open_in_steam(&open_id) {
                    Ok(()) => "Opened in Steam. Subscribe there, wait for the download, then press Refresh in Installed.".to_string(),
                    Err(error) => error,
                });
                cx.notify();
            }));

        let download_id = item.id.clone();
        let download = (!installed && !self.settings.steam_user.is_empty()).then(|| {
            button("steamcmd-download", if downloading { "Downloading..." } else { "Download with steamcmd" }, false)
                .justify_center()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.download_workshop(download_id.clone(), cx);
                }))
        });

        let close = close_button("close-workshop").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.workshop.selected = None;
            cx.notify();
        }));

        div()
            .id("workshop-details")
            .relative()
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(theme::card()))
            .border_l_1()
            .border_color(rgb(theme::line()))
            .child(
                div()
                    .id("workshop-details-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(
                        div()
                            .h(px(theme::DETAILS_WIDTH - 32.))
                            .flex_none()
                            .rounded_lg()
                            .overflow_hidden()
                            .child(picture(item.preview.as_deref(), index)),
                    )
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child(item.title.clone()))
                    .children(apply)
                    .child(open)
                    .children(download)
                    .children(self.workshop.notice.clone().map(|notice| div().text_color(rgb(theme::muted())).child(notice)))
                    .child(fact("Subscribers", item.subscribers.to_string()))
                    .child(fact("Tags", item.tags.join(", ")))
                    .child(div().text_color(rgb(theme::muted())).child(description)),
            )
<<<<<<< HEAD
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(item.title.clone()))
            .children(apply)
            .child(open)
            .children(download)
            .children(self.workshop.notice.clone().map(|notice| div().text_color(rgb(theme::MUTED)).child(notice)))
            .child(fact("Subscribers", item.subscribers.to_string()))
            .child(fact("Tags", item.tags.join(", ")))
            .child(div().text_color(rgb(theme::MUTED)).child(description))
=======
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
            .child(close)
    }

    pub(crate) fn workshop_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let state = &self.workshop;
        let details = state.selected.map(|index| self.workshop_details(index, cx));
        let panel = if details.is_some() { theme::DETAILS_WIDTH } else { 0. };
        let width = f32::from(window.viewport_size().width) - theme::SIDEBAR_WIDTH - panel - 2. * theme::GAP;
        let columns = (((width + theme::GAP) / (theme::CELL + theme::GAP)) as usize).max(1);
        let rows = state.items.len().div_ceil(columns);

        let search = text_field("workshop-search", &self.search_focus, &state.query, "Search the Workshop", 300., window)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    // Enter searches right away and cancels the pending timer.
                    this.search_epoch += 1;
                    this.fetch_workshop(cx);
                } else if edit_text(&mut this.workshop.query, event, 60) {
                    cx.notify();
                    this.schedule_search(true, cx);
                }
            }));
        let room = f32::from(window.viewport_size().height) - 170.;
        let filter = self.filter_menu(self.workshop_filter_sections(), room, cx);
        let sort = self.sort_menu(
            state.sort.label(),
            "arrow-down",
            WorkshopSort::ALL.iter().map(|sort| sort.label()).collect(),
            WorkshopSort::ALL.iter().position(|&sort| sort == state.sort).unwrap_or(0),
            None,
            |this, i, cx| {
                this.workshop.sort = WorkshopSort::ALL[i];
                this.fetch_workshop(cx);
            },
            cx,
        );

        let (message, color) = match (&state.error, state.loading) {
            (Some(error), _) => (error.clone(), theme::red_text()),
            (None, true) => ("Loading...".to_string(), theme::muted()),
            (None, false) => (format!("{} wallpapers. Searches as you type.", state.items.len()), theme::muted()),
        };

        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p(px(theme::GAP))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(heading("Workshop", "Browse wallpapers from the Steam Workshop"))
                            .child(button("refresh-workshop", "Refresh", false).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.fetch_workshop(cx),
                            ))),
                    )
                    .child(div().flex().items_center().gap_2().child(search).child(filter).child(sort))
                    .child(div().text_color(rgb(color)).child(message))
                    .child(
                        uniform_list(
                            "workshop-grid",
                            rows,
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|row| {
                                        let end = ((row + 1) * columns).min(this.workshop.items.len());
                                        let cards: Vec<_> =
                                            (row * columns..end).map(|i| this.workshop_card(i, cx)).collect();
                                        div().flex().gap(px(theme::GAP)).pb(px(theme::GAP)).children(cards)
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .flex_1(),
                    ),
            )
            .children(details)
    }
}
