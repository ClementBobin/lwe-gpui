//! Plain data types shared across the app. Add new structs and enums here.

mod command;
mod display;
mod filter;
mod page;
mod playlist;
mod settings;
mod wallpaper;
mod workshop;

pub use command::Command;
pub use display::Display;
pub use filter::KindFilter;
pub use page::Page;
pub use playlist::{Playlist, PlaylistDraft, Running};
pub use settings::{Scaling, Settings};
pub use wallpaper::Wallpaper;
pub use workshop::{WorkshopItem, WorkshopSort, WorkshopState};
