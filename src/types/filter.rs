/// Wallpaper type filter of the Installed screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    All,
    Scene,
    Video,
    Web,
}

impl KindFilter {
    pub const ALL: [KindFilter; 4] =
        [KindFilter::All, KindFilter::Scene, KindFilter::Video, KindFilter::Web];

    pub fn label(self) -> &'static str {
        match self {
            KindFilter::All => "All",
            KindFilter::Scene => "Scene",
            KindFilter::Video => "Video",
            KindFilter::Web => "Web",
        }
    }

    /// Whether a wallpaper of this lowercase `kind` passes the filter.
    pub fn matches(self, kind: &str) -> bool {
        self == KindFilter::All || kind == self.label().to_lowercase()
    }
}
