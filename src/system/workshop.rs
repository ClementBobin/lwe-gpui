//! Steam Workshop access: search through the Steamworks SDK (see `steam_browse`), preview
//! images, opening an item in Steam, and downloading with `steamcmd`.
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
    library::{APP_ID, WORKSHOP},
    system::steam_browse::{self, Reply, Request},
    types::{Creator, Filters, QueryKind, WorkshopItem},
};

/// Gives an item's size without a key.
const DETAILS_URL: &str = "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/";

fn agent() -> Agent {
    Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into()
}

/// Ids and user names go on a command line, so only plain characters are accepted.
fn plain(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// One request to the Workshop.
pub struct Query {
    /// Ranking of the results.
    pub query_type: QueryKind,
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
pub fn search(query: &Query, filters: &Filters) -> Result<Found, String> {
    let text = query.text.trim();
    let query_type = if text.is_empty() { query.query_type } else { QueryKind::TextSearch };
    // The query's own tags, then the ones the filter menu can ask of the server.
    let mut tags: Vec<String> = query.tags.clone();
    for tag in filters.server_tags() {
        if !tags.iter().any(|known| known.eq_ignore_ascii_case(&tag)) {
            tags.push(tag);
        }
    }
    let reply = steam_browse::ask(Request::Query {
        query_type,
        text: text.to_string(),
        tags,
        trend_days: query.trend_days.filter(|_| query_type == QueryKind::Trend),
        page: query.page.max(1) as u32,
    });
    let (items, total) = match reply {
        Reply::Found { items, total } => (items, total),
        Reply::Failed(error) => return Err(error),
        Reply::Creator { .. } => return Err("Unexpected reply from Steam".into()),
    };
    let mut found: Vec<(WorkshopItem, Option<String>)> = items
        .into_iter()
        .filter(|(item, _)| plain(&item.id))
        .filter(|(item, _)| filters.matches_workshop(&item.tags))
        .take(query.per_page)
        .collect();
    let agent = agent();

    std::thread::scope(|scope| {
        let handles: Vec<_> = found
            .iter_mut()
            .map(|(item, url)| {
                let agent = agent.clone();
                scope.spawn(move || {
                    item.preview = url.as_deref().and_then(|url| download_image(&agent, "previews", &item.id, url));
                })
            })
            .collect();
        for handle in handles {
            let _ = handle.join();
        }
    });
    Ok(Found { items: found.into_iter().map(|(item, _)| item).collect(), total })
}

/// What Steam knows about one item. Blocking.
pub fn item(id: &str) -> Result<WorkshopItem, String> {
    let steam_id = id.parse().map_err(|_| "Invalid item id".to_string())?;
    match steam_browse::ask(Request::Item(steam_id)) {
        Reply::Found { items, .. } => {
            let found = items.into_iter().map(|(item, _)| item).find(|item| item.id == id);
            found.ok_or_else(|| "Steam does not know this item".into())
        }
        Reply::Failed(error) => Err(error),
        Reply::Creator { .. } => Err("Unexpected reply from Steam".into()),
    }
}

/// Name and picture of an author. Blocking.
pub fn creator(id: &str) -> Result<Creator, String> {
    let steam_id = id.parse().map_err(|_| "Invalid Steam id".to_string())?;
    match steam_browse::ask(Request::Creator(steam_id)) {
        Reply::Creator { name } => Ok(Creator { name, avatar: avatar(steam_id) }),
        Reply::Failed(error) => Err(error),
        Reply::Found { .. } => Err("Unexpected reply from Steam".into()),
    }
}

/// The author's picture, from the public profile page (no key needed). The SDK is not used for
/// it: it returns a "?" placeholder for strangers until their picture has arrived.
fn avatar(steam_id: u64) -> Option<PathBuf> {
    let agent = agent();
    let url = format!("https://steamcommunity.com/profiles/{steam_id}/?xml=1");
    let body = agent.get(&url).call().ok()?.body_mut().read_to_string().ok()?;
    // Not the "avatars" folder, which may hold saved placeholders.
    download_image(&agent, "creator-avatars", &steam_id.to_string(), parse_avatar(&body)?)
}

/// The first `avatarMedium` of a profile's XML (later ones belong to groups).
fn parse_avatar(xml: &str) -> Option<&str> {
    let (_, rest) = xml.split_once("<avatarMedium>")?;
    let (value, _) = rest.split_once("</avatarMedium>")?;
    let value = value.trim();
    let url = value.strip_prefix("<![CDATA[").and_then(|v| v.strip_suffix("]]>")).unwrap_or(value);
    url.starts_with("https://").then_some(url)
}

/// Download size of an item in bytes. Blocking.
pub fn size(id: &str) -> Option<u64> {
    let mut response = agent().post(DETAILS_URL).send_form([("itemcount", "1"), ("publishedfileids[0]", id)]).ok()?;
    let body = response.body_mut().read_to_string().ok()?;
    parse_size(&serde_json::from_str(&body).ok()?)
}

fn parse_size(json: &Value) -> Option<u64> {
    let size = &json["response"]["publishedfiledetails"][0]["file_size"];
    // Steam sends some numbers as strings.
    size.as_u64().or_else(|| size.as_str()?.parse().ok()).filter(|&bytes| bytes > 0)
}

/// Saves a preview in the cache folder (once) and returns its path.
fn download_image(agent: &Agent, folder: &str, id: &str, url: &str) -> Option<PathBuf> {
    let dir = config::cache_dir().join(folder);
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
    open_steam_page("CommunityFilePage", id)
}

/// Opens a wallpaper's folder in the desktop's file manager.
pub fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open the folder (xdg-open): {error}"))
}

/// Opens a person's community profile in the Steam client.
pub fn open_profile(steam_id: &str) -> Result<(), String> {
    open_steam_page("SteamIDPage", steam_id)
}

fn open_steam_page(page: &str, id: &str) -> Result<(), String> {
    if !plain(id) {
        return Err("Invalid Steam id".to_string());
    }
    Command::new("xdg-open")
        .arg(format!("steam://url/{page}/{id}"))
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
        .args(["+login", user, "+workshop_download_item", &APP_ID.to_string(), id, "+quit"])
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn takes_the_profile_avatar_first() {
        let xml = "<profile><avatarMedium><![CDATA[https://a/me.jpg]]></avatarMedium>\
                   <group><avatarMedium><![CDATA[https://a/group.jpg]]></avatarMedium></group></profile>";
        assert_eq!(parse_avatar(xml), Some("https://a/me.jpg"));
        assert_eq!(parse_avatar("<response><error>none</error></response>"), None);
    }

    #[test]
    fn reads_the_size_as_number_or_text() {
        let reply = |size: Value| json!({ "response": { "publishedfiledetails": [{ "file_size": size }] } });
        assert_eq!(parse_size(&reply(json!("1048576"))), Some(1_048_576));
        assert_eq!(parse_size(&reply(json!(5))), Some(5));
        assert_eq!(parse_size(&reply(json!(0))), None);
    }
}
