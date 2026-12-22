//! Steam Workshop access: search through the Steam Web API, preview images,
//! opening an item in Steam, and downloading with `steamcmd`.
//!
//! Blocking calls. Run them on a background thread.

use std::{
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

use serde_json::Value;
use ureq::Agent;

use crate::{
    config,
    library::WORKSHOP,
    types::{Filters, QUERY_TEXT_SEARCH, QUERY_TREND, WorkshopItem},
};

const WALLPAPER_ENGINE: &str = "431960";
const QUERY_URL: &str = "https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/";

fn agent() -> Agent {
    Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into()
}

/// Ids and user names go on a command line, so only plain characters are accepted.
fn plain(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Said when there is no Steam Web API key.
pub const NO_KEY: &str = "Browsing needs a Steam Web API key. Get one at steamcommunity.com/dev/apikey, \
                          then set steam_api_key in ~/.config/lwe-gpui/settings.json (or STEAM_API_KEY).";

/// One request to the Workshop.
pub struct Query {
    /// Steam's `EPublishedFileQueryType`.
    pub query_type: u32,
    /// Words to search for. Anything here makes it a text search, whatever `query_type` says.
    pub text: String,
    /// Tags every item must have.
    pub tags: Vec<String>,
    /// For trend queries: how many days back to look.
    pub trend_days: Option<u32>,
    /// Page number from 1, and items per page.
    pub page: usize,
    pub per_page: usize,
}

/// One page of results.
pub struct Found {
    pub items: Vec<WorkshopItem>,
    /// How many results Steam has for the query as a whole (all pages).
    pub total: usize,
}

/// Searches the Workshop and downloads the preview images of the page.
/// `filters` goes to Steam as required tags where it can, and is applied again to what comes back.
pub fn search(key: &str, query: &Query, filters: &Filters) -> Result<Found, String> {
    if key.is_empty() {
        return Err(NO_KEY.to_string());
    }
    let text = query.text.trim();
    let query_type = if text.is_empty() { query.query_type } else { QUERY_TEXT_SEARCH };
    let mut params: Vec<(String, String)> = [
        ("key", key.to_string()),
        ("appid", WALLPAPER_ENGINE.to_string()),
        ("query_type", query_type.to_string()),
        ("page", query.page.max(1).to_string()),
        ("numperpage", query.per_page.to_string()),
        ("return_tags", "true".to_string()),
        ("return_previews", "true".to_string()),
        ("return_short_description", "true".to_string()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect();
    if let (QUERY_TREND, Some(days)) = (query_type, query.trend_days) {
        params.push(("days".into(), days.to_string()));
    }
    if !text.is_empty() {
        params.push(("search_text".into(), text.to_string()));
    }
    // The query's own tags, then the ones the filter menu can ask of the server.
    let mut required: Vec<String> = query.tags.clone();
    for tag in filters.server_tags() {
        if !required.iter().any(|known| known.eq_ignore_ascii_case(&tag)) {
            required.push(tag);
        }
    }
    if !required.is_empty() {
        params.push(("match_all_tags".into(), "true".into()));
        for (i, tag) in required.into_iter().enumerate() {
            params.push((format!("requiredtags[{i}]"), tag));
        }
    }

    // Error texts must never contain the key.
    let hide = |error: String| error.replace(key, "***");
    let agent = agent();
    let mut response = agent
        .get(QUERY_URL)
        .query_pairs(params)
        .call()
        .map_err(|error| hide(format!("Steam request failed: {error}")))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| hide(format!("Steam request failed: {error}")))?;
    let json: Value = serde_json::from_str(&body).map_err(|error| format!("Unexpected reply from Steam: {error}"))?;

    let total = json["response"]["total"].as_u64().unwrap_or(0) as usize;
    let files = json["response"]["publishedfiledetails"].as_array().cloned().unwrap_or_default();
    let mut found: Vec<(WorkshopItem, Option<String>)> = files
        .iter()
        .filter_map(|file| {
            let item = WorkshopItem {
                id: file["publishedfileid"].as_str()?.to_string(),
                title: file["title"].as_str().unwrap_or("Untitled").to_string(),
                description: file["short_description"].as_str().unwrap_or_default().to_string(),
                creator: file["creator"].as_str().unwrap_or_default().to_string(),
                tags: file["tags"]
                    .as_array()
                    .map(|tags| tags.iter().filter_map(|t| t["tag"].as_str()).map(str::to_string).collect())
                    .unwrap_or_default(),
                subscribers: file["lifetime_subscriptions"]
                    .as_u64()
                    .or_else(|| file["subscriptions"].as_u64())
                    .unwrap_or(0),
                preview: None,
            };
            Some((item, file["preview_url"].as_str().map(str::to_string)))
        })
        .filter(|(item, _)| plain(&item.id))
        .filter(|(item, _)| filters.matches_workshop(&item.tags))
        .collect();

    std::thread::scope(|scope| {
        let handles: Vec<_> = found
            .iter_mut()
            .map(|(item, url)| {
                let agent = agent.clone();
                scope.spawn(move || {
                    item.preview = url.as_deref().and_then(|url| download_preview(&agent, &item.id, url));
                })
            })
            .collect();
        for handle in handles {
            let _ = handle.join();
        }
    });
    Ok(Found { items: found.into_iter().map(|(item, _)| item).collect(), total })
}

/// Saves a preview in the cache folder (once) and returns its path.
fn download_preview(agent: &Agent, id: &str, url: &str) -> Option<PathBuf> {
    let dir = config::cache_dir().join("previews");
    for extension in ["jpg", "png", "gif"] {
        let cached = dir.join(format!("{id}.{extension}"));
        if cached.is_file() {
            return Some(cached);
        }
    }
    let mut response = agent.get(url).call().ok()?;
    let bytes = response.body_mut().read_to_vec().ok()?;
    let extension = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else {
        "jpg"
    };
    fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{id}.{extension}"));
    fs::write(&path, bytes).ok()?;
    Some(path)
}

/// Opens the item's Workshop page in the Steam client, where you can subscribe.
/// Steam then downloads it into your library; use Refresh in Installed afterwards.
pub fn open_in_steam(id: &str) -> Result<(), String> {
    if !plain(id) {
        return Err("Invalid item id".to_string());
    }
    Command::new("xdg-open")
        .arg(format!("steam://url/CommunityFilePage/{id}"))
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open Steam (xdg-open): {error}"))
}

/// Downloads an item with `steamcmd` into this app's own folder, which the library also scans.
/// The account must own Wallpaper Engine and have logged in with `steamcmd` once before
/// (it cannot ask for a password or Steam Guard code here).
pub fn steamcmd_download(user: &str, id: &str) -> Result<(), String> {
    if !plain(id) || !plain(user) {
        return Err("Invalid Steam user name or item id".to_string());
    }
    let dir = config::data_dir().join("workshop");
    let status = Command::new("steamcmd")
        .arg("+force_install_dir")
        .arg(&dir)
        .args(["+login", user, "+workshop_download_item", WALLPAPER_ENGINE, id, "+quit"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .map_err(|error| format!("Could not run steamcmd: {error}"))?;
    if !status.success() || !dir.join(WORKSHOP).join(id).is_dir() {
        return Err(format!(
            "steamcmd did not download the item ({status}). Log in once with `steamcmd +login {user}`, \
             and check that the account owns Wallpaper Engine."
        ));
    }
    Ok(())
}
