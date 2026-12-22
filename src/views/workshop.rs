use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, KeyDownEvent, Stateful, Window, div, hsla,
    linear_color_stop, linear_gradient, point, prelude::*, px, rgb,
};

use crate::{
    app::{ApplyTarget, Shell},
    system::{meta::format_size, steam, workshop},
    theme,
    types::{
        AgeRating, DISCOVER_LIMIT, DISCOVER_SECTIONS, DiscoverSection, FilterGroup, KINDS, Rating, SectionState,
        WORKSHOP_RESOLUTIONS, WORKSHOP_TAGS, WorkshopItem, WorkshopMode, WorkshopSort, kind_label, normalize,
    },
    ui::{
        button, close_button, edit_text, fact_icon, heading, icon, icon_button, picture, primary_button, tag_chips,
        text_field,
        tooltip,
    },
    views::filters::{FilterOption, FilterSection},
};

/// Height of a section's title line.
const HEAD_H: f32 = 44.;
/// Space under a section.
const SECTION_GAP: f32 = 12.;
/// Height of the page list under the Browse grid.
const PAGER_H: f32 = 64.;
/// How far outside the window previews are still drawn, so they are ready when scrolled to.
const MARGIN: f32 = 400.;

/// Page numbers to show, with `None` for a gap: 1 2 3 ... 1000, or 1 ... 41 42 43 ... 1000.
fn page_numbers(current: usize, last: usize) -> Vec<Option<usize>> {
    let mut shown = std::collections::BTreeSet::from([1, last]);
    shown.extend(current.saturating_sub(1).max(1)..=(current + 1).min(last));
    if current <= 3 {
        shown.extend(1..=3.min(last));
    }
    let mut out = Vec::new();
    let mut before = 0;
    for page in shown {
        if before != 0 && page > before + 1 {
            out.push(None);
        }
        out.push(Some(page));
        before = page;
    }
    out
}

/// Five stars, filled to the tenth of a star, with the number and the vote count.
fn rating_row(rating: Option<Rating>) -> Div {
    const SIZE: f32 = 16.;
    let stars = rating.map_or(0., Rating::stars);
    let row = (0..5).map(move |i| {
        let fill = (stars - i as f32).clamp(0., 1.);
        div()
            .relative()
            .size(px(SIZE))
            .flex_none()
            .child(icon("star", SIZE, theme::muted()))
            // The filled star is cut off at the fraction this star stands for.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h(px(SIZE))
                    .w(px(SIZE * fill))
                    .overflow_hidden()
                    .child(icon("star-filled", SIZE, theme::accent())),
            )
    });
    let label = match rating {
        Some(rating) => format!("{stars:.1} / 5 ({} vote{})", rating.votes, if rating.votes == 1 { "" } else { "s" }),
        None => "Not rated".to_string(),
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().flex().children(row))
        .child(div().text_xs().text_color(rgb(theme::muted())).child(label))
}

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

    /// One preview card. `unique` keeps its element id different from every other card on the page.
    fn workshop_card(&self, item: &WorkshopItem, unique: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let selected = self.workshop.selected.as_ref().is_some_and(|chosen| chosen.id == item.id);
        let chosen = item.clone();
        div()
            .id(ElementId::NamedInteger("workshop-card".into(), unique as u64))
            .size(px(theme::CELL))
            .flex_none()
            .relative()
            .rounded_xl()
            .overflow_hidden()
            .border_2()
            .border_color(if selected { rgb(theme::fg()).into() } else { hsla(0., 0., 0., 0.) })
            .cursor_pointer()
            .child(picture(item.preview.as_deref(), unique, self.settings.animate_previews))
            // The title sits on a fade to black, so it stays readable on any preview and in
            // both themes (hence the fixed white text).
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .px_3()
                    .pt_8()
                    .pb_2()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(hsla(0., 0., 0., 0.), 0.),
                        linear_color_stop(hsla(0., 0., 0., 0.85), 1.),
                    ))
                    .text_sm()
                    .text_color(rgb(0xffffff))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(item.title.clone()),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.workshop.selected = Some(chosen.clone());
                this.workshop.notice = None;
                this.unsubscribe_armed = None;
                this.steam_note.clear();
                this.load_creator(chosen.creator.clone(), cx);
                if chosen.size == 0 {
                    this.load_size(chosen.id.clone(), cx);
                }
                cx.notify();
            }))
    }

    /// Cards laid out in rows of `columns`. Each row has a fixed height, which is what lets the page
    /// skip drawing the rows that are far out of view.
    fn card_rows(&self, items: &[WorkshopItem], columns: usize, first: usize, cx: &mut Context<Self>) -> Vec<Div> {
        items
            .chunks(columns)
            .enumerate()
            .map(|(row, chunk)| {
                let cards: Vec<_> = chunk
                    .iter()
                    .enumerate()
                    .map(|(i, item)| self.workshop_card(item, first + row * columns + i, cx))
                    .collect();
                div().flex().flex_none().gap(px(theme::GAP)).pb(px(theme::GAP)).h(px(theme::CELL + theme::GAP)).children(cards)
            })
            .collect()
    }

    /// A line of text that takes the place of a row of cards.
    fn row_message(text: String, color: u32) -> Div {
        div().h(px(theme::CELL + theme::GAP)).flex_none().text_color(rgb(color)).child(text)
    }

    /// One Discover section: its title, "See more", the star, and a couple of rows of previews.
    fn discover_section(
        &self,
        section: &'static DiscoverSection,
        number: usize,
        state: Option<&SectionState>,
        columns: usize,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = section.id;
        let starred = self.settings.workshop_favorites.iter().any(|favorite| favorite == id);
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(px(HEAD_H))
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(section.title))
            .child(
                div()
                    .id(("see-more", number))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .text_color(rgb(theme::muted()))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::fg())))
                    .child("See more")
                    .child(icon("arrow-down", 11., theme::muted()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_workshop_section(id, cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id(("favorite", number))
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(if starred {
                        icon("star-filled", 15., theme::fg())
                    } else {
                        icon("star", 15., theme::muted())
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_workshop_favorite(id);
                        cx.notify();
                    })),
            );

        let items: &[WorkshopItem] = state.map_or(&[], |state| &state.items[..state.items.len().min(DISCOVER_LIMIT)]);
        let rows: Vec<Div> = if !items.is_empty() {
            self.card_rows(items, columns, number * 100, cx)
        } else {
            vec![match state {
                Some(SectionState { error: Some(error), .. }) => Self::row_message(error.clone(), theme::red_text()),
                Some(SectionState { loading: false, .. }) => Self::row_message("Nothing found".into(), theme::muted()),
                _ => Self::row_message("Loading...".into(), theme::muted()),
            }]
        };
        div().h(px(height)).flex_none().flex().flex_col().child(head).children(rows).into_any_element()
    }

    /// The Discover page as blocks of known height. Blocks far from the window are empty spacers.
    fn discover_blocks(&self, columns: usize, top: f32, view: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // Starred sections first, each group in the default order.
        let starred = |section: &&'static DiscoverSection| {
            self.settings.workshop_favorites.iter().any(|favorite| favorite == section.id)
        };
        let ordered: Vec<&'static DiscoverSection> =
            DISCOVER_SECTIONS.iter().filter(starred).chain(DISCOVER_SECTIONS.iter().filter(|s| !starred(s))).collect();

        let mut blocks = Vec::new();
        let mut y = 0.;
        for (number, section) in ordered.into_iter().enumerate() {
            let state = self.workshop.sections.get(section.id);
            let shown = state.map_or(0, |state| state.items.len().min(DISCOVER_LIMIT));
            let rows = if shown == 0 { 1 } else { shown.div_ceil(columns) };
            let height = HEAD_H + rows as f32 * (theme::CELL + theme::GAP) + SECTION_GAP;
            if y + height >= top - MARGIN && y <= top + view + MARGIN {
                blocks.push(self.discover_section(section, number, state, columns, height, cx));
            } else {
                blocks.push(div().h(px(height)).flex_none().into_any_element());
            }
            y += height;
        }
        blocks
    }

    /// "Previous 1 2 3 ... 1000 Next".
    fn pager(&self, cx: &mut Context<Self>) -> Div {
        let current = self.workshop.page;
        let last = self.workshop.total_pages();
        let step = |id: &'static str, label: &'static str, target: usize, enabled: bool, before: bool, cx: &mut Context<Self>| {
            let arrow = icon(if before { "chevron-left" } else { "chevron-right" }, 13., theme::muted());
            let mut button = div()
                .id(id)
                .flex()
                .items_center()
                .gap_1()
                .h(px(28.))
                .px_2()
                .rounded_md()
                .text_sm()
                .text_color(rgb(theme::muted()))
                .opacity(if enabled { 1. } else { 0.4 });
            button = if before { button.child(arrow).child(label) } else { button.child(label).child(arrow) };
            if enabled {
                button = button
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.goto_workshop_page(target, cx)));
            }
            button
        };
        let numbers: Vec<AnyElement> = page_numbers(current, last)
            .into_iter()
            .map(|page| match page {
                None => div().px_1().text_color(rgb(theme::muted())).child("...").into_any_element(),
                Some(page) => div()
                    .id(("page", page))
                    .min_w(px(28.))
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .bg(rgb(if page == current { theme::raised() } else { theme::bg() }))
                    .hover(|style| style.bg(rgb(theme::raised())))
                    .child(page.to_string())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.goto_workshop_page(page, cx)))
                    .into_any_element(),
            })
            .collect();
        div()
            .h(px(PAGER_H))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .child(step("page-previous", "Previous", current.saturating_sub(1), current > 1, true, cx))
            .children(numbers)
            .child(step("page-next", "Next", current + 1, current < last, false, cx))
    }

    /// The Browse grid: rows of previews and the page list, again as blocks of known height.
    fn browse_blocks(&self, columns: usize, top: f32, view: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = &self.workshop;
        if state.items.is_empty() {
            let text = match (&state.error, state.loading) {
                (Some(error), _) => return vec![Self::row_message(error.clone(), theme::red_text()).into_any_element()],
                (None, true) => "Loading...",
                (None, false) => "Nothing found",
            };
            return vec![Self::row_message(text.into(), theme::muted()).into_any_element()];
        }
        let row_height = theme::CELL + theme::GAP;
        let mut blocks = Vec::new();
        let rows = self.card_rows(&state.items, columns, 0, cx);
        // Rebuild only the rows near the window; the others become spacers.
        for (row, content) in rows.into_iter().enumerate() {
            let y = row as f32 * row_height;
            if y + row_height >= top - MARGIN && y <= top + view + MARGIN {
                blocks.push(content.into_any_element());
            } else {
                blocks.push(div().h(px(row_height)).flex_none().into_any_element());
            }
        }
        blocks.push(self.pager(cx).into_any_element());
        blocks
    }

    fn workshop_details(&self, item: WorkshopItem, cx: &mut Context<Self>) -> Stateful<Div> {
        let installed_at = self.library.iter().position(|w| w.key() == item.id);
        let downloading = self.workshop.downloading.as_deref() == Some(item.id.as_str());
        let description: String = item.description.chars().take(300).collect();
        let animate = self.settings.animate_previews;

        let cover = div()
            .h(px(theme::DETAILS_WIDTH - 32.))
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .child(picture(item.preview.as_deref(), 0, animate));

        let title = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(item.title.clone()))
            .child(rating_row(item.rating))
            .children((!item.creator.is_empty()).then(|| self.creator_row(item.creator.clone(), cx)));

        // Once downloaded the wallpaper can be applied from here (to one monitor or all).
        // Before that: Subscribe, and a steamcmd download when a Steam user is set.
        let busy = self.steam_job.is_some();
        let subscribe_id = item.id.clone();
        let subscribe = primary_button(
            "workshop-subscribe",
            Some("download"),
            if busy { "Waiting for Steam..." } else { "Subscribe" },
        )
        .flex_1()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.steam_request(steam::Action::Subscribe, vec![subscribe_id.clone()], cx);
        }));
        let download_id = item.id.clone();
        let download = (!self.settings.steam_user.is_empty()).then(|| {
            icon_button("workshop-download", "download")
                .border_1()
                .border_color(rgb(theme::line()))
                .tooltip(tooltip(if downloading { "Downloading..." } else { "Download with steamcmd" }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.download_workshop(download_id.clone(), cx);
                }))
        });
        let open_id = item.id.clone();
        let open_in_steam = icon_button("open-in-steam", "external-link")
            .border_1()
            .border_color(rgb(theme::line()))
            .tooltip(tooltip("Open in Steam"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.workshop.notice = Some(match workshop::open_in_steam(&open_id) {
                    Ok(()) => "Opened in Steam.".to_string(),
                    Err(error) => error,
                });
                cx.notify();
            }));
        let action = match installed_at {
            Some(library_index) => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.apply_button(ApplyTarget::Wallpaper(library_index), cx))
                .child(self.unsubscribe_button(item.id.clone(), cx))
                .into_any_element(),
            None => div().flex().gap_1().child(subscribe).children(download).child(open_in_steam).into_any_element(),
        };

        let facts = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(fact_icon("layers", "Type", item.kind().unwrap_or_else(|| "N/A".to_string())))
            .child(fact_icon("monitor", "Resolution", item.resolution().unwrap_or("N/A").to_string()))
            .child(fact_icon("users", "Subscribers", item.subscribers.to_string()))
            .child(fact_icon(
                "hard-drive",
                "Size",
                if item.size > 0 { format_size(item.size) } else { "N/A".to_string() },
            ));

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
                    .gap_4()
                    .p_4()
                    .child(cover)
                    .child(title)
                    .child(action)
                    .children(self.steam_line())
                    .children(self.workshop.notice.clone().map(|notice| {
                        div().text_xs().text_color(rgb(theme::muted())).child(notice)
                    }))
                    .child(div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line())))
                    .child(facts)
                    .children(tag_chips(item.tags.clone()))
                    .children((!description.is_empty()).then(|| {
                        div().text_xs().text_color(rgb(theme::muted())).child(description)
                    })),
            )
            .child(close)
    }

    /// The author's picture and name; a click opens the profile in Steam.
    fn creator_row(&self, id: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let found = self.workshop.creators.get(&id);
        let creator = found.and_then(Option::as_ref);
        let name = match (creator, found) {
            (Some(creator), _) => creator.name.clone(),
            (None, Some(_)) => "Loading...".to_string(),
            (None, None) => id.clone(),
        };
        let avatar = creator.and_then(|creator| creator.avatar.clone()).map(|path| {
            div().size(px(24.)).flex_none().rounded_full().overflow_hidden().child(picture(Some(&path), 1, false))
        });
        div()
            .id("workshop-creator")
            .flex()
            .items_center()
            .gap_2()
            .text_color(rgb(theme::muted()))
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(theme::fg())))
            .children(avatar)
            .child(div().min_w_0().truncate().child(format!("by {name}")))
            .child(icon("external-link", 12., theme::muted()))
            .tooltip(tooltip("Open the creator's profile in Steam"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Err(error) = workshop::open_profile(&id) {
                    this.workshop.notice = Some(error);
                    cx.notify();
                }
            }))
    }

    /// "Unsubscribe", which asks to be pressed twice.
    pub(crate) fn unsubscribe_button(&self, id: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let ids = vec![id];
        let armed = self.unsubscribe_armed.as_ref() == Some(&ids);
        let label = if self.steam_job.is_some() {
            "Waiting for Steam..."
        } else if armed {
            "Click again to unsubscribe"
        } else {
            "Unsubscribe"
        };
        button("unsubscribe", label, armed).justify_center().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.press_unsubscribe(ids.clone(), cx);
        }))
    }

    /// Progress or result of the last Steam request.
    pub(crate) fn steam_line(&self) -> Option<Div> {
        let text = match &self.steam_job {
            Some(job) if job.total > 1 => {
                let verb = match job.action {
                    steam::Action::Subscribe => "Subscribing",
                    steam::Action::Unsubscribe => "Unsubscribing",
                };
                format!("{verb}... {}/{}", job.done, job.total)
            }
            _ => self.steam_note.clone(),
        };
        (!text.is_empty()).then(|| div().flex_none().text_xs().text_color(rgb(theme::muted())).child(text))
    }

    pub(crate) fn workshop_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let state = &self.workshop;
        let details = state.selected.clone().map(|item| self.workshop_details(item, cx));
        let panel = if details.is_some() { theme::DETAILS_WIDTH } else { 0. };
        let width = f32::from(window.viewport_size().width) - theme::SIDEBAR_WIDTH - panel - 2. * theme::GAP;
        let columns = (((width + theme::GAP) / (theme::CELL + theme::GAP)) as usize).max(1);
        let view = f32::from(window.viewport_size().height);
        let top = (-f32::from(self.workshop_scroll.offset().y)).max(0.);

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
        let room = view - 170.;
        let filter = self.filter_menu(self.workshop_filter_sections(), room, cx);
        let sort = self.sort_menu(
            state.sort.label(),
            "arrow-down",
            WorkshopSort::ALL.iter().map(|sort| sort.label()).collect(),
            WorkshopSort::ALL.iter().position(|&sort| sort == state.sort).unwrap_or(0),
            None,
            |this, i, cx| {
                this.workshop.sort = WorkshopSort::ALL[i];
                // The Discover sections have their own order; the grid is what the sort changes.
                this.workshop.items.clear();
                if this.workshop.mode == WorkshopMode::Browse && this.workshop.open_section.is_none() {
                    this.fetch_workshop(cx);
                }
            },
            cx,
        );

        // Discover / Browse.
        let mode_button = |id: &'static str, glyph: &'static str, mode: WorkshopMode, cx: &mut Context<Self>| {
            let on = state.mode == mode;
            div()
                .id(id)
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if on { theme::raised() } else { theme::bg() }))
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon(glyph, 15., if on { theme::fg() } else { theme::muted() }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_workshop_mode(mode, cx)))
        };
        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(mode_button("workshop-discover", "compass", WorkshopMode::Discover, cx))
            .child(mode_button("workshop-browse", "grid-2x2", WorkshopMode::Browse, cx))
            .child(search)
            .child(filter)
            .child(sort);

        // "<- Trending" above a section opened with See more.
        let section_title = state.open_section.and_then(crate::types::find_section).map(|section| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("workshop-back")
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme::raised())))
                        .child(icon("arrow-left", 15., theme::fg()))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_workshop_section(cx))),
                )
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(section.title))
        });

        let blocks = match state.mode {
            WorkshopMode::Discover => match &state.error {
                Some(error) if state.sections.is_empty() => {
                    vec![Self::row_message(error.clone(), theme::red_text()).into_any_element()]
                }
                _ => self.discover_blocks(columns, top, view, cx),
            },
            WorkshopMode::Browse => self.browse_blocks(columns, top, view, cx),
        };
        let scroll_area = div()
            .id("workshop-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.workshop_scroll)
            .flex()
            .flex_col()
            .children(blocks);
        let to_top = (top > 400.).then(|| {
            div()
                .id("workshop-to-top")
                .absolute()
                .bottom_4()
                .right_4()
                .size(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgb(theme::card()))
                .border_1()
                .border_color(rgb(theme::line()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::raised())))
                .child(icon("arrow-up", 15., theme::fg()))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.workshop_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }))
        });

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
                            .child(heading("Workshop", "Browse wallpapers from Steam Workshop"))
                            .child(button("refresh-workshop", "Refresh", false).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.fetch_workshop(cx),
                            ))),
                    )
                    .child(toolbar)
                    .children(section_title)
                    .child(div().relative().flex_1().min_h_0().child(scroll_area).children(to_top)),
            )
            .children(details)
    }
}
