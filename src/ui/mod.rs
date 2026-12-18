//! Small reusable pieces. Add new shared widgets here.

mod artwork;
mod button;
mod form;
mod text;
mod text_input;

pub use artwork::{artwork, picture};
pub use button::button;
pub use form::{row, section, switch};
pub use text::{fact, heading};
pub use text_input::{edit_text, text_field};
