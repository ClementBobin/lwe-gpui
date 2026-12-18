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

    pub fn label(self) -> &'static str {
        match self {
            Page::Installed => "Installed",
            Page::Workshop => "Workshop",
            Page::Playlists => "Playlists",
            Page::Displays => "Displays",
            Page::Settings => "Settings",
        }
    }
}
