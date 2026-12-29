use crate::ui::keyboard::grid_move;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, KeyDownEvent, Window, div, hsla, linear_color_stop,
    linear_gradient, prelude::*, px, rgb, uniform_list, ScrollStrategy,
};

use std::collections::HashMap;

use crate::{
    app::Shell,
    theme,
    types::{
        AgeRating, Compat, FilterGroup, Filters, KINDS, LibrarySort, Wallpaper, is_category_tag, kind_label, normalize,
    },
    ui::{artwork, edit_text, icon, icon_button, motion, pill, search_field, tooltip},
    views::filters::{FilterOption, FilterSection},
};

/// Side padding of the Installed page: tighter than other pages, to give the grid the room.
const PAD: f32 = 20.;

impl Shell {
    /// One square wallpaper tile in the grid, `side` px wide.
    fn card(&self, index: usize, side: f32, cursor: bool, cx: &mut Context<Self>) -> AnyElement {
        let wallpaper = &self.library[index];
        let selected = self.selected == Some(index);
        let hidden = self.hidden.contains(&wallpaper.key());
        let ticked = self.checked.contains(&wallpaper.key());
        let multi = self.multi_select;
        let on: Vec<&str> =
            self.screens.iter().filter(|&&(_, w)| w == index).map(|(screen, _)| screen.as_str()).collect();
        let playing = (!on.is_empty()).then(|| format!("On {}", on.join(", ")));
        // Cards animate in for a moment after the page opens, not each time they scroll into view.
        let arriving = motion::full() && self.entered.elapsed() < std::time::Duration::from_millis(600);
        let opacity = if hidden { 0.55 } else { 1. };
        let compat = self
            .compat
            .get(&wallpaper.key())
            .map(|record| record.status)
            .filter(|&status| status != Compat::Unknown && self.settings.show_compat_dot);
        let card = div()
            .id(("card", index))
            .size(px(side))
            .flex_none()
            .relative()
            .rounded_xl()
            .overflow_hidden()
            .border_2()
            .border_color(if cursor {
                rgb(theme::fg()).into()
            } else if selected || ticked {
                rgb(theme::accent()).into()
            } else {
                hsla(0., 0., 0., 0.)
            })
            .opacity(opacity)
            .cursor_pointer()
            .when(motion::full(), |card| card.hover(|style| style.top(px(-theme::custom().animation.hover_lift_px))))
            .child(artwork(wallpaper, index, self.settings.animate_previews))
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
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(wallpaper.title.clone()),
            )
            // Hidden wallpapers (only seen in the hidden view) carry a crossed eye.
            .children((hidden && !multi).then(|| {
                div().absolute().top_2().left_2().child(icon("eye-off", 16., 0xffffff))
            }))
            // Select mode: a box in the top left corner.
            .children(multi.then(|| {
                div()
                    .absolute()
                    .top_2()
                    .left_2()
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(hsla(0., 0., 0., 0.55))
                    .child(icon(if ticked { "square-check" } else { "square" }, 18., if ticked { theme::accent() } else { 0xffffff }))
            }))
            // Top left: this wallpaper is playing on a monitor.
            .children(playing.filter(|_| !multi && !hidden).map(|text| {
                div()
                    .absolute()
                    .top_2()
                    .left_2()
                    .max_w(px(side - 36.))
                    .px_2()
                    .rounded_full()
                    .bg(rgb(0x06121c))
                    .text_xs()
                    .text_color(rgb(0xe8eef4))
                    .truncate()
                    .child(text)
            }))
            // Top right: how well it runs (only once it is known).
            .children(compat.map(|status| {
                div()
                    .absolute()
                    .top_2()
                    .right_2()
                    .size(px(9.))
                    .rounded_full()
                    .bg(rgb(status.color()))
                    .border_1()
                    .border_color(hsla(0., 0., 0., 0.5))
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_card(index);
                cx.notify();
            }));
        if arriving {
            motion::stagger(card, ("card-in", index), index, opacity)
        } else {
            card.into_any_element()
        }
    }

    /// A click or Enter on a tile: ticks it in Select mode, else shows its details.
    fn open_card(&mut self, index: usize) {
        if self.multi_select {
            let key = self.library[index].key();
            if !self.checked.remove(&key) {
                self.checked.insert(key);
            }
        } else {
            self.select(index);
        }
    }

    /// Arrows, Home and End move in the grid; Enter or Space opens the tile.
    fn on_grid_key(&mut self, key: &str, shown: &[usize], columns: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = shown.len().checked_sub(1) else { return };
        let at = self.grid_cursor.min(last);
        if let Some(next) = grid_move(key, at, columns, shown.len()) {
            self.grid_cursor = next;
            self.grid_scroll.scroll_to_item(next / columns.max(1), ScrollStrategy::Nearest);
        } else if key == "enter" || key == "space" {
            self.open_card(shown[at]);
            if !self.multi_select {
                window.focus(&self.details_focus, cx);
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// "3840x2160", or "Unknown" until the size has been read (or when there is no image or video).
    fn resolution_label(&self, wallpaper: &Wallpaper) -> String {
        self.meta
            .get(&wallpaper.key())
            .and_then(|meta| meta.resolution)
            .map_or_else(|| "Unknown".to_string(), |(width, height)| format!("{width}x{height}"))
    }

    /// Whether the wallpaper at library position `index` passes every filter.
    fn passes_filters(&self, index: usize, filters: &Filters) -> bool {
        let wallpaper = &self.library[index];
        if filters.count() == 0 {
            return true;
        }
        let tags: Vec<String> = wallpaper.tag_list().iter().map(|tag| tag.to_lowercase()).collect();
        let status = self.compat.get(&wallpaper.key()).map_or(Compat::Unknown, |record| record.status);
        filters.allows(FilterGroup::Tags, &tags)
            && filters.allows(FilterGroup::Compat, &[status.label().to_lowercase()])
            && filters.allows(FilterGroup::Resolution, &[normalize(&self.resolution_label(wallpaper))])
            && filters.allows(FilterGroup::Rating, &[wallpaper.rating.key()])
            && filters.allows(FilterGroup::Kind, std::slice::from_ref(&wallpaper.kind))
    }

    /// Library positions that pass the filters and the search, in the chosen order.
    /// Hidden wallpapers only show in the hidden view, and then they are the only ones.
    pub(crate) fn shown_wallpapers(&self) -> Vec<usize> {
        let offered = (0..self.library.len())
            .filter(|&i| self.hidden.contains(&self.library[i].key()) == self.view_hidden)
            .collect();
        self.arrange(offered, &self.filters, &self.library_applied, self.library_sort, self.sort_desc)
    }

    /// Filters, searches and sorts library positions.
    pub(crate) fn arrange(
        &self,
        offered: Vec<usize>,
        filters: &Filters,
        query: &str,
        sort: LibrarySort,
        descending: bool,
    ) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        let mut shown: Vec<usize> = offered
            .into_iter()
            .filter(|&i| self.passes_filters(i, filters))
            .filter(|&i| query.is_empty() || self.library[i].title.to_lowercase().contains(&query))
            .collect();
        // What is not read yet counts as 0, so it sorts last when descending.
        let number = |i: usize, read: fn(&crate::types::WallpaperMeta) -> u64| {
            self.meta.get(&self.library[i].key()).map_or(0, read)
        };
        shown.sort_by_cached_key(|&i| {
            let primary = match sort {
                LibrarySort::Name => 0,
                LibrarySort::DateAdded => number(i, |meta| meta.added),
                LibrarySort::Size => number(i, |meta| meta.size_bytes),
                LibrarySort::Recent => number(i, |meta| meta.modified),
            };
            (primary, self.library[i].title.to_lowercase())
        });
        if descending {
            shown.reverse();
        }
        shown
    }

    /// The categories of the Installed filter menu, built from what the library holds.
    pub(crate) fn installed_filter_sections(&self) -> Vec<FilterSection> {
        // Tags: every distinct tag, A to Z, without the ones that have their own category.
        let mut tags: HashMap<String, String> = HashMap::new();
        for wallpaper in &self.library {
            for tag in wallpaper.tag_list().into_iter().filter(|tag| !is_category_tag(tag)) {
                tags.entry(tag.to_lowercase()).or_insert(tag);
            }
        }
        let mut tags: Vec<(String, String)> = tags.into_iter().collect();
        tags.sort();

        // Resolutions: Unknown first, then the biggest first.
        let mut resolutions: HashMap<String, u64> = HashMap::new();
        for wallpaper in &self.library {
            let label = self.resolution_label(wallpaper);
            let pixels = self
                .meta
                .get(&wallpaper.key())
                .and_then(|meta| meta.resolution)
                .map_or(u64::MAX, |(width, height)| u64::from(width) * u64::from(height));
            resolutions.insert(label, pixels);
        }
        let mut resolutions: Vec<(String, u64)> = resolutions.into_iter().collect();
        resolutions.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        vec![
            FilterSection {
                title: "TAGS",
                group: FilterGroup::Tags,
                options: tags.into_iter().map(|(key, label)| FilterOption { key, label, dot: None }).collect(),
            },
            FilterSection {
                title: "COMPATIBILITY",
                group: FilterGroup::Compat,
                options: Compat::ALL
                    .iter()
                    .map(|status| FilterOption {
                        key: status.label().to_lowercase(),
                        label: status.label().to_string(),
                        dot: Some(status.color()),
                    })
                    .collect(),
            },
            FilterSection {
                title: "RESOLUTION",
                group: FilterGroup::Resolution,
                options: resolutions
                    .into_iter()
                    .map(|(label, _)| FilterOption { key: normalize(&label), label, dot: None })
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

    /// The bar of select mode: how many are ticked, select all / none, and Hide or Show.
    fn selection_bar(&self, shown_keys: &[String], cx: &mut Context<Self>) -> Div {
        let count = self.checked.len();
        let all = shown_keys.to_vec();
        let hide = !self.view_hidden;
        let ticked: Vec<String> = self.checked.iter().cloned().collect();
        let action = pill(
            "selection-action",
            if hide { "eye-off" } else { "eye" },
            if hide { format!("Hide {count}") } else { format!("Show {count} again") },
            false,
            count > 0,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if !ticked.is_empty() {
                this.set_hidden_for(ticked.clone(), hide);
                cx.notify();
            }
        }));
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_2()
            .child(div().text_color(rgb(theme::muted())).child(format!("{count} selected")))
            .child(pill("select-all", "square-check", "Select all shown", false, false).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.checked = all.iter().cloned().collect();
                    cx.notify();
                },
            )))
            .child(pill("select-none", "x", "Clear", false, false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.checked.clear();
                cx.notify();
            })))
            .child(action)
            .child(self.uninstall_button("selection-uninstall", self.installed_ticked(), cx))
    }

    /// The ticked wallpapers that have files to remove.
    fn installed_ticked(&self) -> Vec<String> {
        self.library
            .iter()
            .filter(|w| w.dir.is_some())
            .map(Wallpaper::key)
            .filter(|key| self.checked.contains(key))
            .collect()
    }

    pub(crate) fn installed(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let shown = self.shown_wallpapers();
        let shown_keys: Vec<String> = shown.iter().map(|&i| self.library[i].key()).collect();

        // The drawer of the rail layout floats over the grid and takes no room.
        let details = if self.settings.layout.docks_details() { theme::details_width() } else { 0. };
        let width = f32::from(window.viewport_size().width)
            - theme::nav_width()
            - details
            - 2. * PAD;
        let columns = (((width + theme::GAP) / (self.settings.grid_size.min_cell() + theme::GAP)) as usize).max(1);
        // Cards share the row evenly, so there is no ragged gap on the right.
        let side = ((width - (columns - 1) as f32 * theme::GAP) / columns as f32).max(80.);
        let row_height = side + theme::GAP;
        let rows = shown.len().div_ceil(columns);
        let source = if self.view_hidden {
            "Hidden wallpapers. They stay installed and are skipped by Random."
        } else if self.real { "Wallpapers downloaded to your system" } else { "Placeholder wallpapers (no Steam library found)" };

        // An open drawer covers the right edge, so the toolbar keeps clear of it.
        let covered = if !self.settings.layout.docks_details() && self.selected.is_some() {
            theme::details_width() - PAD
        } else {
            0.
        };
        let search = search_field(
            "installed-search",
            &self.search_focus,
            &self.library_query,
            "Search (Ctrl+F)",
            (width - covered - 432.).clamp(170., 420.),
            window,
        )
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            if edit_text(&mut this.library_query, event, 60) {
                cx.notify();
                this.schedule_search(false, cx);
            }
        }));

        let filter = self.filter_button(cx);
        let sort = self.sort_menu(
            self.library_sort.label(),
            if self.sort_desc { "arrow-down" } else { "arrow-up" },
            LibrarySort::ALL.iter().map(|sort| sort.label()).collect(),
            LibrarySort::ALL.iter().position(|&sort| sort == self.library_sort).unwrap_or(0),
            Some(self.sort_desc),
            |this, i, _| {
                this.library_sort = LibrarySort::ALL[i];
                this.sort_desc = this.library_sort.starts_descending();
            },
            cx,
        );

        let (count, keys_shown) = (shown.len(), shown.clone());

        let tool = |id: &'static str, icon_name: &'static str, tip: &'static str, on: bool| {
            icon_button(id, icon_name)
                .border_1()
                .border_color(rgb(if on { theme::accent() } else { theme::line() }))
                .bg(rgb(if on { theme::accent_soft() } else { theme::card() }))
                .tooltip(tooltip(tip))
        };
        let direction = tool(
            "sort-direction",
            if self.sort_desc { "arrow-down" } else { "arrow-up" },
            "Reverse sort direction",
            false,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.sort_desc = !this.sort_desc;
            cx.notify();
        }));
        let hidden = tool(
            "view-hidden",
            "eye-off",
            if self.view_hidden { "Back to library" } else { "Show hidden wallpapers" },
            self.view_hidden,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_hidden(!this.view_hidden);
            cx.notify();
        }));
        let select = tool("select-mode", "square-check", "Select several", self.multi_select).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.multi_select = !this.multi_select;
                this.checked.clear();
                this.selected = None;
                cx.notify();
            },
        ));
        let refresh = tool("refresh-library", "refresh", "Refresh library", false).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.unsubscribed.clear();
                this.refresh_library();
                cx.notify();
            },
        ));
        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .pr(px(covered))
            .child(search)
            .child(filter)
            .child(sort)
            .child(direction)
            .child(hidden)
            .child(select)
            .child(refresh);
        // Only said when the grid shows something other than the installed wallpapers.
        let note = (self.view_hidden || !self.real)
            .then(|| div().text_xs().text_color(rgb(theme::muted())).child(source));

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(PAD))
            .pt_4()
            .gap_3()
            .child(toolbar)
            .children(self.filters_open.then(|| {
                self.filter_panel(self.installed_filter_sections(), 300., cx).mr(px(covered))
            }))
            .children(note)
            .children(self.multi_select.then(|| self.selection_bar(&shown_keys, cx)))
            .children(self.steam_line().map(|line| line.flex().justify_center()))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .track_focus(&self.grid_focus)
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        this.on_grid_key(&event.keystroke.key, &keys_shown, columns, window, cx);
                    }))
                    .child(
                        // Only the visible rows are built, so large libraries stay cheap.
                        uniform_list(
                            "grid",
                            rows,
                            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                                let cursor = this.grid_focus.is_focused(window).then(|| this.grid_cursor.min(count.saturating_sub(1)));
                                range
                                    .map(|row| {
                                        let cards: Vec<_> = shown
                                            .iter()
                                            .skip(row * columns)
                                            .take(columns)
                                            .enumerate()
                                            .map(|(column, &i)| this.card(i, side, cursor == Some(row * columns + column), cx))
                                            .collect();
                                        div()
                                            .h(px(row_height))
                                            // Room for the card that lifts under the pointer.
                                            .pt(px(4.))
                                            .flex()
                                            .gap(px(theme::GAP))
                                            .children(cards)
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .track_scroll(&self.grid_scroll)
                        .flex_1(),
                    ),
            )
    }
}
