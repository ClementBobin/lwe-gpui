use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyDownEvent, Stateful, Window, div, hsla, prelude::*, px, rgb,
    uniform_list,
};

use crate::{
    app::Shell,
    system::workshop,
    theme,
    types::WorkshopSort,
    ui::{button, edit_text, fact, heading, picture, text_field},
};

impl Shell {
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
            .border_color(rgb(if selected { theme::FG } else { theme::BG }))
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

        let close = button("close-workshop", "Close", false)
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.workshop.selected = None;
                cx.notify();
            }));

        div()
            .id("workshop-details")
            .w(px(theme::DETAILS_WIDTH))
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(theme::CARD))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .h(px(theme::DETAILS_WIDTH - 32.))
                    .flex_none()
                    .rounded_lg()
                    .overflow_hidden()
                    .child(picture(item.preview.as_deref(), index)),
            )
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(item.title.clone()))
            .child(open)
            .children(download)
            .children(self.workshop.notice.clone().map(|notice| div().text_color(rgb(theme::MUTED)).child(notice)))
            .child(fact("Subscribers", item.subscribers.to_string()))
            .child(fact("Tags", item.tags.join(", ")))
            .child(div().text_color(rgb(theme::MUTED)).child(description))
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
                    this.fetch_workshop(cx);
                } else if edit_text(&mut this.workshop.query, event, 60) {
                    cx.notify();
                }
            }));
        let sorts = div().flex().gap_1().children(WorkshopSort::ALL.iter().enumerate().map(|(i, &sort)| {
            button(("workshop-sort", i), sort.label(), state.sort == sort).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.workshop.sort = sort;
                    this.fetch_workshop(cx);
                },
            ))
        }));

        let (message, color) = match (&state.error, state.loading) {
            (Some(error), _) => (error.clone(), 0xf87171),
            (None, true) => ("Loading...".to_string(), theme::MUTED),
            (None, false) => (format!("{} wallpapers. Press Enter to search.", state.items.len()), theme::MUTED),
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
                    .child(div().flex().flex_wrap().items_center().gap_3().child(search).child(sorts))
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
