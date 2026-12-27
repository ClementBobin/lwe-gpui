//! Small reusable pieces. Add new shared widgets here.

mod artwork;
mod button;
mod icon;
pub mod keyboard;
pub mod motion;
mod popup;
mod slider;
mod form;
mod text;
mod text_input;

pub use artwork::{artwork, picture};
pub use button::{button, close_button, danger_button, ghost_button, icon_button, pill, primary_button};
pub use icon::icon;
pub use popup::{color_dot, popup_item, popup_label, popup_rule, tooltip};
pub use slider::{slider, stepper};
pub use form::{row, row_with, settings_card, switch};
pub use text::{fact_icon, heading, tag_chips};
pub use text_input::{edit_text, search_field, text_field};
