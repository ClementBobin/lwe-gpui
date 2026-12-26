use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::types::{Filters, KINDS, WORKSHOP_RESOLUTIONS, kind_label, normalize};

/// One wallpaper of the Steam Workshop.
#[derive(Clone, Serialize, Deserialize)]
pub struct WorkshopItem {
    /// Steam's published file id. Equals the folder name once installed.
    pub id: String,
    pub title: String,
    pub description: String,
    /// Steam id of the author. Steam's list does not include a display name.
    pub creator: String,
    pub tags: Vec<String>,
    pub subscribers: u64,
    /// Downloaded copy of the preview image.
    pub preview: Option<PathBuf>,
    /// Size of the download in bytes, 0 when Steam does not say.
    pub size: u64,
    /// `None` until somebody has voted.
    pub rating: Option<Rating>,
}

/// What Steam's voters think of an item.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rating {
    /// Steam's own score, 0 to 1 (it weighs how many people voted).
    pub score: f32,
    pub votes: u64,
}

impl Rating {
    /// Out of five stars, to one decimal.
    pub fn stars(self) -> f32 {
        (self.score.clamp(0., 1.) * 50.).round() / 10.
    }
}

/// The public profile of an item's author.
#[derive(Clone, PartialEq, Debug)]
pub struct Creator {
    pub name: String,
    /// Downloaded copy of the profile picture.
    pub avatar: Option<PathBuf>,
}

impl WorkshopItem {
    /// "Scene", "Video"... Steam stores the type as a tag.
    pub fn kind(&self) -> Option<String> {
        self.tags.iter().map(|tag| tag.to_lowercase()).find(|tag| KINDS.contains(&tag.as_str())).map(|tag| kind_label(&tag))
    }

    /// "1920 x 1080"... Steam stores the resolution as a tag too.
    pub fn resolution(&self) -> Option<&str> {
        self.tags
            .iter()
            .map(String::as_str)
            .find(|tag| WORKSHOP_RESOLUTIONS.iter().any(|resolution| normalize(resolution) == normalize(tag)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkshopSort {
    #[default]
    Trending,
    Popular,
    Subscribed,
    Newest,
    Updated,
}

impl WorkshopSort {
    pub const ALL: [WorkshopSort; 5] = [
        WorkshopSort::Trending,
        WorkshopSort::Popular,
        WorkshopSort::Subscribed,
        WorkshopSort::Newest,
        WorkshopSort::Updated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WorkshopSort::Trending => "Trending",
            WorkshopSort::Popular => "Most Popular",
            WorkshopSort::Subscribed => "Most Subscribed",
            WorkshopSort::Newest => "Newest",
            WorkshopSort::Updated => "Recently Updated",
        }
    }

    pub fn query_type(self) -> QueryKind {
        match self {
            WorkshopSort::Popular => QueryKind::Popular,
            WorkshopSort::Newest => QueryKind::Newest,
            WorkshopSort::Trending => QueryKind::Trend,
            WorkshopSort::Subscribed => QueryKind::Subscribed,
            WorkshopSort::Updated => QueryKind::Updated,
        }
    }
}

/// How a Workshop query is ranked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum QueryKind {
    Popular,
    Newest,
    Trend,
    Subscribed,
    Updated,
    TextSearch,
}

/// Window of days that trend-based queries look at.
pub const TREND_DAYS: u32 = 30;
/// Items per Discover section: two rows of six on a wide window.
pub const DISCOVER_LIMIT: usize = 12;
/// Items per page of the Browse grid (the fixed page size of a Steamworks query).
pub const PAGE_SIZE: usize = 50;
/// Steam stops answering past this many results, so the page list stops there too.
pub const MAX_RESULTS: usize = 50_000;

/// One row of the Discover page: a title and a query.
pub struct DiscoverSection {
    pub id: &'static str,
    pub title: &'static str,
    pub query_type: QueryKind,
    /// Steam tags the items must have.
    pub tags: &'static [&'static str],
    pub trend_days: Option<u32>,
}

const fn curated(id: &'static str, title: &'static str, tag: &'static [&'static str]) -> DiscoverSection {
    DiscoverSection { id, title, query_type: QueryKind::Trend, tags: tag, trend_days: Some(TREND_DAYS) }
}

/// The Discover sections in their default order: the two pinned ones, then the curated tags.
pub const DISCOVER_SECTIONS: [DiscoverSection; 17] = [
    DiscoverSection { id: "trending", title: "Trending", query_type: QueryKind::Trend, tags: &[], trend_days: Some(TREND_DAYS) },
    DiscoverSection { id: "new", title: "New", query_type: QueryKind::Newest, tags: &[], trend_days: None },
    curated("anime", "Anime", &["Anime"]),
    curated("nature", "Nature", &["Nature"]),
    curated("cyberpunk", "Cyberpunk", &["Cyberpunk"]),
    curated("relaxing", "Relaxing", &["Relaxing"]),
    curated("abstract", "Abstract", &["Abstract"]),
    curated("sci-fi", "Sci-Fi", &["Sci-Fi"]),
    curated("fantasy", "Fantasy", &["Fantasy"]),
    curated("landscape", "Landscape", &["Landscape"]),
    curated("pixel-art", "Pixel Art", &["Pixel art"]),
    curated("retro", "Retro", &["Retro"]),
    curated("music", "Music", &["Music"]),
    curated("technology", "Technology", &["Technology"]),
    curated("game", "Game", &["Game"]),
    curated("animal", "Animal", &["Animal"]),
    curated("cartoon", "Cartoon", &["Cartoon"]),
];

/// The sections that are favorites until the person changes them.
pub const DEFAULT_FAVORITES: [&str; 2] = ["trending", "new"];

pub fn find_section(id: &str) -> Option<&'static DiscoverSection> {
    DISCOVER_SECTIONS.iter().find(|section| section.id == id)
}

/// What the Workshop page is showing.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkshopMode {
    /// Rows of previews, one per section.
    #[default]
    Discover,
    /// One paginated grid: search results, a whole section, or everything by the chosen sort.
    Browse,
}

/// What a Discover section holds right now.
#[derive(Default, Clone)]
pub struct SectionState {
    pub items: Vec<WorkshopItem>,
    pub loading: bool,
    pub error: Option<String>,
}

pub struct WorkshopState {
    pub mode: WorkshopMode,
    pub sections: HashMap<&'static str, SectionState>,
    /// The section being shown whole in Browse ("See more").
    pub open_section: Option<&'static str>,
    /// Browse: the current page of results (the grid), the page number from 1, and the
    /// number of results Steam says there are.
    pub items: Vec<WorkshopItem>,
    pub page: usize,
    pub total: usize,
    pub sort: WorkshopSort,
    pub filters: Filters,
    pub query: String,
    /// True once a first search was started.
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<WorkshopItem>,
    /// What Steam says about installed wallpapers, by id. `None` while the request is running.
    pub installed: HashMap<String, Option<WorkshopItem>>,
    /// Authors looked up so far, by Steam id. `None` while the request is running.
    pub creators: HashMap<String, Option<Creator>>,
    /// Count searches, so a slow old reply cannot replace a newer one.
    pub request: u64,
    pub discover_request: u64,
    /// Id being downloaded with steamcmd.
    pub downloading: Option<String>,
}

impl Default for WorkshopState {
    /// Starts like the reference design: sorted by last update, with only "G" rated items.
    fn default() -> Self {
        let mut filters = Filters::default();
        filters.ratings.insert(crate::types::AgeRating::G.key());
        WorkshopState {
            mode: WorkshopMode::Discover,
            sections: HashMap::new(),
            open_section: None,
            items: Vec::new(),
            page: 1,
            total: 0,
            sort: WorkshopSort::Updated,
            filters,
            query: String::new(),
            loaded: false,
            loading: false,
            error: None,
            selected: None,
            creators: HashMap::new(),
            installed: HashMap::new(),
            request: 0,
            discover_request: 0,
            downloading: None,
        }
    }
}

impl WorkshopState {
    /// Pages of the Browse grid, never past what Steam will answer.
    pub fn total_pages(&self) -> usize {
        self.total.min(MAX_RESULTS).div_ceil(PAGE_SIZE).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(tags: &[&str]) -> WorkshopItem {
        WorkshopItem {
            id: "1".into(),
            title: "t".into(),
            description: String::new(),
            creator: "76561198822470469".into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            subscribers: 0,
            preview: None,
            size: 0,
            rating: None,
        }
    }

    #[test]
    fn type_and_resolution_come_from_the_tags() {
        let item = item(&["Wallpaper", "Scene", "Nature", "Approved", "1920 x 1080", "Everyone"]);
        assert_eq!(item.kind().as_deref(), Some("Scene"));
        assert_eq!(item.resolution(), Some("1920 x 1080"));
    }

    #[test]
    fn stars_keep_one_decimal() {
        let stars = |score| Rating { score, votes: 1 }.stars();
        assert_eq!(stars(0.0), 0.0);
        assert_eq!(stars(0.8666), 4.3);
        assert_eq!(stars(1.2), 5.0);
    }

    #[test]
    fn missing_tags_give_nothing() {
        let item = item(&["Wallpaper", "Nature"]);
        assert_eq!(item.kind(), None);
        assert_eq!(item.resolution(), None);
    }
}
