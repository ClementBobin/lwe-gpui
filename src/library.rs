//! Reads the local Wallpaper Engine library, with placeholders when there is none.

use std::{fs, path::PathBuf};

use crate::{
    config,
    types::{AgeRating, Wallpaper},
};

/// Wallpaper Engine's Steam app id.
pub const APP_ID: u32 = 431960;
/// Where Workshop items of Wallpaper Engine (app 431960) live, inside a Steam folder.
pub const WORKSHOP: &str = "steamapps/workshop/content/431960";
const STEAM_ROOTS: [&str; 3] = [
    ".local/share/Steam",
    ".steam/steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam",
];

fn read(dir: PathBuf) -> Option<Wallpaper> {
    let json = fs::read_to_string(dir.join("project.json")).ok()?;
    let project: serde_json::Value = serde_json::from_str(&json).ok()?;
    let text = |key: &str| project[key].as_str().unwrap_or_default().to_string();
    let tags = project["tags"]
        .as_array()
        .map(|tags| tags.iter().filter_map(|t| t.as_str()).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let author = Some(text("author"))
        .filter(|author| !author.is_empty())
        .unwrap_or_else(|| if project["workshopurl"].is_string() { "Workshop" } else { "Unknown" }.to_string());
    let preview = Some(text("preview"))
        .filter(|name| !name.is_empty())
        .map(|name| dir.join(name))
        .filter(|path| path.is_file());
    // `contentrating` in project.json, or the same word among the tags.
    let rating = AgeRating::from_steam(&text("contentrating"))
        .or_else(|| tags.split(',').find_map(AgeRating::from_steam))
        .unwrap_or(AgeRating::G);
    Some(Wallpaper {
        title: text("title"),
        kind: text("type").to_lowercase(),
        tags,
        rating,
        author,
        preview,
        dir: Some(dir),
    })
}

/// Every folder that can hold wallpapers: the Steam libraries and the steamcmd folder.
fn roots() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut roots: Vec<PathBuf> = STEAM_ROOTS.iter().map(|root| home.join(root).join(WORKSHOP)).collect();
    roots.push(config::data_dir().join("workshop").join(WORKSHOP));
    roots
}

/// Returns the installed wallpapers sorted by title, and whether they are real.
pub fn load() -> (Vec<Wallpaper>, bool) {
    let mut found: Vec<Wallpaper> = roots()
        .into_iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| read(entry.ok()?.path()))
        .collect();
    // Steam folders can be symlinks to each other, which lists an item twice.
    found.sort_by_key(Wallpaper::key);
    found.dedup_by_key(|w| w.key());

    if found.is_empty() {
        let kinds = ["scene", "video", "web"];
        let placeholders = (1..=600).map(|n| Wallpaper {
            title: format!("Placeholder {n:03}"),
            kind: kinds[n % 3].into(),
            tags: "Demo".into(),
            rating: [AgeRating::G, AgeRating::G, AgeRating::Pg13, AgeRating::R][n % 4],
            author: "Workshop".into(),
            dir: None,
            preview: None,
        });
        return (placeholders.collect(), false);
    }
    found.sort_by_key(|w| w.title.to_lowercase());
    (found, true)
}
