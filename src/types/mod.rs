//! Plain data types shared across the app. Add new structs and enums here.

mod audio;
mod command;
mod compat;
mod overrides;
mod display;
mod filter;
mod page;
mod playlist;
mod settings;
mod wallpaper;
mod workshop;

pub(crate) use audio::plan as audio_plan;
pub use command::Command;
pub use compat::{Compat, CompatRecord, classify as classify_compat};
pub use overrides::WallpaperOverride;
pub use display::Display;
pub use filter::{
    AgeRating, FilterGroup, Filters, KINDS, LibrarySort, WORKSHOP_RESOLUTIONS, WORKSHOP_TAGS, is_category_tag, kind_label,
    normalize,
};
pub use page::Page;
pub use playlist::{Playlist, PlaylistDraft, Running};
pub use settings::{GridSize, Scaling, Settings, ThemeMode, parse_size};
pub use wallpaper::{Wallpaper, WallpaperMeta};
pub use workshop::{
    DEFAULT_FAVORITES, DISCOVER_LIMIT, DISCOVER_SECTIONS, DiscoverSection, PAGE_SIZE, QUERY_TEXT_SEARCH, QUERY_TREND, SectionState,
    TREND_DAYS, WorkshopItem, WorkshopMode, WorkshopSort, WorkshopState, find_section,
};
