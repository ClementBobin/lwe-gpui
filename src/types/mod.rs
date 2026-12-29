//! Plain data types shared across the app. Add new structs and enums here.

mod appearance;
mod audio;
mod command;
mod compat;
mod conditions;
mod custom_theme;
mod overrides;
mod display;
mod filter;
pub mod hidden;
mod page;
mod playlist;
mod stop;
pub mod properties;
mod settings;
mod span;
pub mod startup;
mod wallpaper;
mod workshop;

pub use appearance::{LayoutMode, MotionLevel, MotionMode};
pub(crate) use audio::plan as audio_plan;
pub use command::Command;
pub use compat::{Compat, CompatRecord, MAX_SCAN_WORKERS, classify as classify_compat, clean_run_passed, needs_test};
pub use overrides::WallpaperOverride;
pub use display::Display;
pub use custom_theme::{Colors as ThemeColors, CustomTheme, Hex as ThemeHex};
pub use filter::{
    AgeRating, FilterGroup, Filters, KINDS, LibrarySort, WORKSHOP_RESOLUTIONS, WORKSHOP_TAGS, is_category_tag, kind_label,
    normalize,
};
pub use page::Page;
pub use playlist::switch_due;
pub use stop::latest_to_stop;
pub use playlist::{IntervalUnit, Playlist, PlaylistDraft, PlaylistOverrides, Running, parse_interval};
pub use span::{DisplayGroup, Job as SpanJob};
pub(crate) use span::jobs as span_jobs;
pub use settings::{GridSize, Scaling, Settings, ThemeMode, parse_size};
pub use wallpaper::{Wallpaper, WallpaperMeta};
pub use workshop::{Creator, Rating,
    DEFAULT_FAVORITES, DISCOVER_LIMIT, DISCOVER_SECTIONS, DiscoverSection, PAGE_SIZE, QueryKind, SectionState,
    TREND_DAYS, WorkshopItem, WorkshopMode, WorkshopSort, WorkshopState, find_section,
};

