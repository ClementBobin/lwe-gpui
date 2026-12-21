//! Filters and sort orders shared by the Installed and Workshop screens.

use std::collections::HashSet;

/// The five filter categories of the filter menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterGroup {
    Tags,
    Compat,
    Resolution,
    Rating,
    Kind,
}

/// "1920 x 1080" and "1920x1080" are the same resolution.
pub fn normalize(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

/// Content rating, shown as G / PG13 / R. Wallpaper Engine calls them Everyone /
/// Questionable / Mature.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgeRating {
    G,
    Pg13,
    R,
}

impl AgeRating {
    pub const ALL: [AgeRating; 3] = [AgeRating::G, AgeRating::Pg13, AgeRating::R];

    pub fn label(self) -> &'static str {
        match self {
            AgeRating::G => "G",
            AgeRating::Pg13 => "PG13",
            AgeRating::R => "R",
        }
    }

    /// Name of the Steam Workshop tag.
    pub fn steam_tag(self) -> &'static str {
        match self {
            AgeRating::G => "Everyone",
            AgeRating::Pg13 => "Questionable",
            AgeRating::R => "Mature",
        }
    }

    pub fn key(self) -> String {
        self.label().to_lowercase()
    }

    /// Reads "Everyone", "Questionable" or "Mature" (any case).
    pub fn from_steam(name: &str) -> Option<AgeRating> {
        Self::ALL.into_iter().find(|rating| rating.steam_tag().eq_ignore_ascii_case(name.trim()))
    }
}

/// Wallpaper types, as lowercase `project.json` / Workshop tag names.
pub const KINDS: [&str; 4] = ["scene", "video", "web", "application"];

pub fn kind_label(kind: &str) -> String {
    let mut label = kind.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// Tags offered in the Workshop menu (Steam's own list, most used first).
pub const WORKSHOP_TAGS: [&str; 24] = [
    "Anime", "Nature", "Cyberpunk", "Relaxing", "Abstract", "Game", "Landscape", "Girl", "Fantasy", "Sci-Fi",
    "Pixel art", "Animal", "Cartoon", "CGI", "Guy", "Medieval", "Memes", "MMD", "Music", "Retro", "Sports",
    "Technology", "Television", "Vehicle",
];

/// Resolution tags offered in the Workshop menu.
pub const WORKSHOP_RESOLUTIONS: [&str; 7] = [
    "Standard Definition",
    "1280 x 720",
    "1366 x 768",
    "1920 x 1080",
    "2560 x 1440",
    "3840 x 2160",
<<<<<<< HEAD
    "Other resolution",
=======
    "Ultrawide Standard Definition",
    "Ultrawide 2560 x 1080",
    "Ultrawide 3440 x 1440",
    "Dual Standard Definition",
    "Dual 3840 x 1080",
    "Dual 5120 x 1440",
    "Dual 7680 x 2160",
    "Triple Standard Definition",
    "Triple 4096 x 768",
    "Triple 5760 x 1080",
    "Triple 7680 x 1440",
    "Triple 11520 x 2160",
    "Portrait Standard Definition",
    "Portrait 720 x 1280",
    "Portrait 1080 x 1920",
    "Portrait 1440 x 2560",
    "Portrait 2160 x 3840",
    "Other resolution",
    "Dynamic resolution",
>>>>>>> 0ebac353d4e373c64a9c0deed51e21b1e74d3289
];

/// True for tags that already have their own category, so the Tags list leaves them out.
pub fn is_category_tag(tag: &str) -> bool {
    let lower = tag.trim().to_lowercase();
    AgeRating::from_steam(&lower).is_some()
        || KINDS.contains(&lower.as_str())
        || lower.starts_with(|c: char| c.is_ascii_digit())
        || lower.contains("resolution")
        || lower.contains("definition")
        || lower.contains("ultrawide")
}

/// What is selected in each category. A category with nothing selected lets everything
/// through; with several selected, a wallpaper needs to match any one of them.
///
/// Every key is lowercase: tags as written, compatibility by label, resolution as
/// `normalize` gives it, ratings by `AgeRating::key`, types by `KINDS`.
#[derive(Clone, Default)]
pub struct Filters {
    pub tags: HashSet<String>,
    pub compat: HashSet<String>,
    pub resolutions: HashSet<String>,
    pub ratings: HashSet<String>,
    pub kinds: HashSet<String>,
}

impl Filters {
    pub fn set(&self, group: FilterGroup) -> &HashSet<String> {
        match group {
            FilterGroup::Tags => &self.tags,
            FilterGroup::Compat => &self.compat,
            FilterGroup::Resolution => &self.resolutions,
            FilterGroup::Rating => &self.ratings,
            FilterGroup::Kind => &self.kinds,
        }
    }

    fn set_mut(&mut self, group: FilterGroup) -> &mut HashSet<String> {
        match group {
            FilterGroup::Tags => &mut self.tags,
            FilterGroup::Compat => &mut self.compat,
            FilterGroup::Resolution => &mut self.resolutions,
            FilterGroup::Rating => &mut self.ratings,
            FilterGroup::Kind => &mut self.kinds,
        }
    }

    pub fn toggle(&mut self, group: FilterGroup, key: &str) {
        let set = self.set_mut(group);
        if !set.remove(key) {
            set.insert(key.to_string());
        }
    }

    pub fn clear(&mut self) {
        *self = Filters::default();
    }

    /// How many options are selected in total (the number on the filter button).
    pub fn count(&self) -> usize {
        self.tags.len() + self.compat.len() + self.resolutions.len() + self.ratings.len() + self.kinds.len()
    }

    /// Passes when the category is empty or any of `values` is selected.
    pub fn allows(&self, group: FilterGroup, values: &[String]) -> bool {
        let set = self.set(group);
        set.is_empty() || values.iter().any(|value| set.contains(value))
    }

    /// Whether a Workshop item with these Steam tags passes. Resolution, rating and type
    /// are tags on the Workshop, so everything is read from the tag list.
    pub fn matches_workshop(&self, tags: &[String]) -> bool {
        let lower: Vec<String> = tags.iter().map(|tag| tag.to_lowercase()).collect();
        let resolutions: Vec<String> = tags.iter().map(|tag| normalize(tag)).collect();
        let ratings: Vec<String> =
            tags.iter().filter_map(|tag| AgeRating::from_steam(tag)).map(AgeRating::key).collect();
        self.allows(FilterGroup::Tags, &lower)
            && self.allows(FilterGroup::Resolution, &resolutions)
            && self.allows(FilterGroup::Rating, &ratings)
            && self.allows(FilterGroup::Kind, &lower)
    }

    /// Steam tags worth sending with the search: a category with exactly one choice can be
    /// asked of the server (Steam only ANDs tags). Categories with several choices are
    /// filtered here afterwards, so they never hide results the server would have kept.
    pub fn server_tags(&self) -> Vec<String> {
        let mut tags = Vec::new();
        let single = |set: &HashSet<String>| (set.len() == 1).then(|| set.iter().next().cloned()).flatten();
        if let Some(key) = single(&self.tags) {
            tags.extend(WORKSHOP_TAGS.iter().find(|tag| tag.to_lowercase() == key).map(|t| t.to_string()));
        }
        if let Some(key) = single(&self.resolutions) {
            tags.extend(WORKSHOP_RESOLUTIONS.iter().find(|tag| normalize(tag) == key).map(|t| t.to_string()));
        }
        if let Some(key) = single(&self.ratings) {
            tags.extend(AgeRating::ALL.iter().find(|rating| rating.key() == key).map(|r| r.steam_tag().to_string()));
        }
        if let Some(key) = single(&self.kinds) {
            tags.extend(KINDS.iter().find(|kind| **kind == key).map(|kind| kind_label(kind)));
        }
        tags
    }
}

/// Sort order of the Installed screen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    Name,
    DateAdded,
    Size,
    Recent,
}

impl LibrarySort {
    pub const ALL: [LibrarySort; 4] = [LibrarySort::Name, LibrarySort::DateAdded, LibrarySort::Size, LibrarySort::Recent];

    pub fn label(self) -> &'static str {
        match self {
            LibrarySort::Name => "Name",
            LibrarySort::DateAdded => "Date Added",
            LibrarySort::Size => "Size",
            LibrarySort::Recent => "Recent",
        }
    }

    /// Names read best A to Z; dates and sizes read best biggest or newest first.
    pub fn starts_descending(self) -> bool {
        self != LibrarySort::Name
    }
}
