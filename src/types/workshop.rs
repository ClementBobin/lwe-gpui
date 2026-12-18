use std::path::PathBuf;

/// One wallpaper of the Steam Workshop.
#[derive(Clone)]
pub struct WorkshopItem {
    /// Steam's published file id. Equals the folder name once installed.
    pub id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub subscribers: u64,
    /// Downloaded copy of the preview image.
    pub preview: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkshopSort {
    #[default]
    Trending,
    Newest,
    Popular,
}

impl WorkshopSort {
    pub const ALL: [WorkshopSort; 3] = [WorkshopSort::Trending, WorkshopSort::Newest, WorkshopSort::Popular];

    pub fn label(self) -> &'static str {
        match self {
            WorkshopSort::Trending => "Trending",
            WorkshopSort::Newest => "Newest",
            WorkshopSort::Popular => "Most popular",
        }
    }

    /// Steam's `EPublishedFileQueryType` value.
    pub fn query_type(self) -> u32 {
        match self {
            WorkshopSort::Popular => 0,
            WorkshopSort::Newest => 1,
            WorkshopSort::Trending => 3,
        }
    }
}

#[derive(Default)]
pub struct WorkshopState {
    pub items: Vec<WorkshopItem>,
    pub sort: WorkshopSort,
    pub query: String,
    /// True once a first search was started.
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<usize>,
    /// Counts searches, so a slow old reply cannot replace a newer one.
    pub request: u64,
    /// Id being downloaded with steamcmd.
    pub downloading: Option<String>,
    pub notice: Option<String>,
}
