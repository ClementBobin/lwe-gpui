//! Small reusable pieces. Add new shared widgets here.

mod artwork;
mod button;
mod icon;
mod slider;
mod form;
mod text;
mod text_input;

pub use artwork::{artwork, picture};
pub use button::{button, danger_button, ghost_button, icon_button, pill, primary_button};
pub use icon::icon;
pub use slider::slider;
pub use form::{row, section, switch};
pub use text::{fact, fact_icon, heading};
pub use text_input::{edit_text, search_field, text_field};
