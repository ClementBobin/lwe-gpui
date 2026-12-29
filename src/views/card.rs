//! The parts of the details card, shared by the Workshop and Installed panels.

use crate::ui::keyboard::Keyboard as _;
use gpui::{AnyElement, ClickEvent, Context, Div, FocusHandle, FontWeight, ScrollHandle, Stateful, div, prelude::*, px, rgb};

use crate::{
    app::Shell,
    system::{meta::format_size, workshop},
    theme,
    types::Rating,
    ui::{fact_icon, icon, picture, tooltip},
};

/// How much of a description the card shows.
const DESCRIPTION_CHARS: usize = 300;

/// A divider line between the blocks of the card.
pub fn divider() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(theme::line()))
}

/// The preview at the top, `height` px tall.
pub fn cover(height: f32, content: impl IntoElement) -> Div {
    div().relative().h(px(height)).flex_none().rounded_xl().overflow_hidden().child(content)
}

/// Title, then the rating and the author when they are known.
pub fn title_block(title: String, rating: Option<AnyElement>, author: Option<AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_lg().font_weight(FontWeight::BOLD).child(title))
        .children(rating)
        .children(author)
}

/// Type, resolution, subscribers (when known) and size.
pub fn facts(kind: String, resolution: String, subscribers: Option<u64>, size: u64) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(fact_icon("layers", "Type", kind))
        .child(fact_icon("monitor", "Resolution", resolution))
        .children(subscribers.map(|count| fact_icon("users", "Subscribers", count.to_string())))
        .child(fact_icon("hard-drive", "Size", if size > 0 { format_size(size) } else { "N/A".to_string() }))
}

pub fn description(text: &str) -> Option<Div> {
    let short: String = text.chars().take(DESCRIPTION_CHARS).collect();
    (!short.is_empty()).then(|| div().text_xs().text_color(rgb(theme::muted())).child(short))
}

/// The side panel: an optional fixed `header`, a scrolling column, and a close button that
/// stays put.
pub fn panel(
    id: &'static str,
    header: Vec<AnyElement>,
    content: Vec<AnyElement>,
    close: impl IntoElement,
    focus: &FocusHandle,
    scroll: &ScrollHandle,
) -> Stateful<Div> {
    div()
        .id(id)
        .track_focus(focus)
        .tab_group()
        .relative()
        .w(px(theme::details_width()))
        .flex_none()
        .flex()
        .flex_col()
        .bg(rgb(theme::card()))
        .border_l_1()
        .border_color(rgb(theme::line()))
        .when(!header.is_empty(), |panel| panel.child(div().flex_none().flex().flex_col().gap_3().p_4().pb_2().children(header)))
        .child(
            div()
                .id((id, 1usize))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .flex()
                .flex_col()
                .gap_4()
                .p_4()
                .children(content),
        )
        .child(close)
}

/// Five stars, filled to the tenth of a star, with the number and the vote count.
pub fn rating_row(rating: Option<Rating>) -> Div {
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
    /// The author's picture and name; a click opens the profile in Steam.
    pub(crate) fn creator_row(&self, id: String, cx: &mut Context<Self>) -> Stateful<Div> {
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
            .id("creator")
            .keyboard()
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
                    this.steam_note = error;
                    cx.notify();
                }
            }))
    }
}
