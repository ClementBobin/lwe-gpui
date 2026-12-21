//! Small reusable pieces. Add new shared widgets here.

mod artwork;
mod button;
mod icon;
mod popup;
mod slider;
mod form;
mod text;
mod text_input;

pub use artwork::{artwork, picture};
pub use button::{button, close_button, danger_button, ghost_button, icon_button, pill, primary_button};
pub use icon::icon;
<<<<<<< HEAD
pub use popup::{color_dot, popup_item, popup_label, popup_rule};
=======
pub use popup::{color_dot, popup_item, popup_label, popup_rule, tooltip};
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
pub use slider::slider;
pub use form::{row, row_with, settings_card, switch};
pub use text::{fact, fact_icon, heading};
pub use text_input::{edit_text, search_field, text_field};
