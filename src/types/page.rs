/// A screen of the app, selected from the sidebar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Installed,
    Workshop,
    Playlists,
    Displays,
    Settings,
}

impl Page {
    pub const ALL: [Page; 5] =
        [Page::Installed, Page::Workshop, Page::Playlists, Page::Displays, Page::Settings];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Page::Installed => "Installed",
            Page::Workshop => "Workshop",
            Page::Playlists => "Playlists",
            Page::Displays => "Displays",
            Page::Settings => "Settings",
        }
    }

    /// Name of the sidebar icon (see `assets.rs`).
    pub fn icon(self) -> &'static str {
        match self {
            Page::Installed => "download",
            Page::Workshop => "compass",
            Page::Playlists => "list",
            Page::Displays => "monitor",
            Page::Settings => "settings",
        }
    }
}
