//! Browsing the Workshop through the Steamworks SDK: queries and author profiles.
//!
//! Like `steam`, the SDK runs in a helper process, so Steam only shows Wallpaper Engine as
//! running while it is needed. The helper answers one JSON request per line on stdin and is
//! closed after a while without requests.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{LazyLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use steamworks::{AppIDs, AppId, Client, SteamId, UGCQueryType, UGCStatisticType, UGCType};

use crate::types::{QUERY_TEXT_SEARCH, Rating, WorkshopItem};

pub const BROWSE: &str = "browse";
const PREFIX: &str = "lwe-steam reply ";
const WALLPAPER_ENGINE: u32 = 431960;
/// Close the helper after this long without a request.
const IDLE: Duration = Duration::from_secs(45);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const PROFILE_TIMEOUT: Duration = Duration::from_secs(5);
/// Side of Steam's medium avatar.
const AVATAR: u32 = 64;

#[derive(Serialize, Deserialize, Debug)]
pub enum Request {
    Query {
        /// Steam's `EUGCQuery` value.
        query_type: u32,
        text: String,
        tags: Vec<String>,
        trend_days: Option<u32>,
        page: u32,
    },
    Creator(u64),
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    /// Each item with the address of its preview image.
    Found { items: Vec<(WorkshopItem, Option<String>)>, total: usize },
    Creator { name: String, avatar: Option<Vec<u8>> },
    Failed(String),
}

enum Message {
    Ask(Request, mpsc::Sender<Reply>),
    Close(mpsc::Sender<()>),
}

/// The thread that owns the helper process.
static SESSION: LazyLock<mpsc::Sender<Message>> = LazyLock::new(|| {
    let (sender, messages) = mpsc::channel();
    thread::spawn(move || serve(messages));
    sender
});

/// Sends a request to the helper, starting it if needed. Blocking: not for the UI thread.
pub fn ask(request: Request) -> Reply {
    let (sender, reply) = mpsc::channel();
    let _ = SESSION.send(Message::Ask(request, sender));
    reply.recv().unwrap_or_else(|_| Reply::Failed("The Steam helper is gone".into()))
}

/// Closes the helper now, so Steam can remove unsubscribed files. Blocking.
pub fn close() {
    let (sender, done) = mpsc::channel();
    let _ = SESSION.send(Message::Close(sender));
    let _ = done.recv();
}

struct Helper {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Helper {
    fn start() -> Result<Self, String> {
        let failed = |error: std::io::Error| format!("Could not start the Steam helper: {error}");
        let mut child = Command::new(std::env::current_exe().map_err(failed)?)
            .args([super::steam::FLAG, BROWSE])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("Could not talk to the Steam helper".into());
        };
        Ok(Self { child, input, output: BufReader::new(output) })
    }

    fn exchange(&mut self, request: &Request) -> Option<Reply> {
        let line = serde_json::to_string(request).ok()?;
        // A helper that could not connect has already written why, so read even if this fails.
        let _ = writeln!(self.input, "{line}");
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line).ok()? == 0 {
                return None;
            }
            // The Steam library may print lines of its own.
            if let Some(json) = line.strip_prefix(PREFIX) {
                return serde_json::from_str(json).ok();
            }
        }
    }

    fn stop(self) {
        let Self { mut child, input, output } = self;
        drop((input, output));
        let _ = child.wait();
    }
}

fn serve(messages: mpsc::Receiver<Message>) {
    let mut helper: Option<Helper> = None;
    loop {
        match messages.recv_timeout(IDLE) {
            Ok(Message::Ask(request, answer)) => {
                if helper.is_none() {
                    match Helper::start() {
                        Ok(started) => helper = Some(started),
                        Err(error) => {
                            let _ = answer.send(Reply::Failed(error));
                            continue;
                        }
                    }
                }
                let reply = helper.as_mut().and_then(|helper| helper.exchange(&request));
                // After a failure, the next request starts afresh (Steam may be running by then).
                if matches!(reply, None | Some(Reply::Failed(_))) {
                    if let Some(helper) = helper.take() {
                        helper.stop();
                    }
                }
                let _ = answer.send(reply.unwrap_or_else(|| Reply::Failed("The Steam helper stopped".into())));
            }
            Ok(Message::Close(done)) => {
                if let Some(helper) = helper.take() {
                    helper.stop();
                }
                let _ = done.send(());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(helper) = helper.take() {
                    helper.stop();
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn say(reply: &Reply) {
    if let Ok(json) = serde_json::to_string(reply) {
        println!("{PREFIX}{json}");
    }
}

/// The helper's side: answers requests until stdin closes.
pub fn helper() {
    let client = match Client::init_app(AppId(WALLPAPER_ENGINE)) {
        Ok(client) => client,
        Err(error) => {
            let error = error.to_string().replace('\n', " ");
            say(&Reply::Failed(format!(
                "Browsing needs Steam running, with an account that owns Wallpaper Engine ({error})"
            )));
            return;
        }
    };
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let reply = match serde_json::from_str(&line) {
            Ok(Request::Query { query_type, text, tags, trend_days, page }) => {
                query(&client, query_type, &text, &tags, trend_days, page).unwrap_or_else(Reply::Failed)
            }
            Ok(Request::Creator(id)) => creator(&client, id),
            Err(error) => Reply::Failed(format!("Bad request: {error}")),
        };
        say(&reply);
    }
}

fn kind_of(query_type: u32) -> UGCQueryType {
    match query_type {
        0 => UGCQueryType::RankedByVote,
        1 => UGCQueryType::RankedByPublicationDate,
        3 => UGCQueryType::RankedByTrend,
        9 => UGCQueryType::RankedByTotalUniqueSubscriptions,
        QUERY_TEXT_SEARCH => UGCQueryType::RankedByTextSearch,
        _ => UGCQueryType::RankedByLastUpdatedDate,
    }
}

fn query(
    client: &Client,
    query_type: u32,
    text: &str,
    tags: &[String],
    trend_days: Option<u32>,
    page: u32,
) -> Result<Reply, String> {
    let mut query = client
        .ugc()
        .query_all(kind_of(query_type), UGCType::Items, AppIDs::ConsumerAppId(AppId(WALLPAPER_ENGINE)), page.max(1))
        .map_err(|error| error.to_string())?
        .set_match_any_tag(false);
    for tag in tags {
        query = query.add_required_tag(tag);
    }
    if let Some(days) = trend_days {
        query = query.set_ranked_by_trend_days(days);
    }
    if !text.is_empty() {
        query = query.set_search_text(text);
    }
    let (sender, answer) = mpsc::channel();
    query.fetch(move |result| {
        let reply = result.map_err(|error| format!("Steam request failed: {error}")).map(|results| {
            let items = (0..results.returned_results())
                .filter_map(|i| {
                    let found = results.get(i)?;
                    let votes = u64::from(found.num_upvotes) + u64::from(found.num_downvotes);
                    let item = WorkshopItem {
                        id: found.published_file_id.0.to_string(),
                        title: found.title,
                        description: found.description,
                        creator: found.owner.raw().to_string(),
                        tags: found.tags,
                        subscribers: results
                            .statistic(i, UGCStatisticType::UniqueSubscriptions)
                            .unwrap_or(0),
                        preview: None,
                        size: u64::from(found.file_size),
                        rating: (votes > 0).then_some(Rating { score: found.score, votes }),
                    };
                    Some((item, results.preview_url(i)))
                })
                .collect();
            Reply::Found { items, total: results.total_results() as usize }
        });
        let _ = sender.send(reply);
    });
    let asked = Instant::now();
    while asked.elapsed() < ANSWER_TIMEOUT {
        client.run_callbacks();
        if let Ok(reply) = answer.try_recv() {
            return reply;
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err("Steam did not answer".into())
}

fn creator(client: &Client, id: u64) -> Reply {
    let friends = client.friends();
    let id = SteamId::from_raw(id);
    // True when Steam has to fetch the profile first.
    let fetching = friends.request_user_information(id, false);
    let person = friends.get_friend(id);
    let asked = Instant::now();
    loop {
        client.run_callbacks();
        let name = person.name();
        let known = !name.is_empty() && name != "[unknown]";
        let avatar = person.medium_avatar();
        if known && (!fetching || avatar.is_some()) {
            return Reply::Creator { name, avatar };
        }
        if asked.elapsed() > PROFILE_TIMEOUT {
            return if known {
                Reply::Creator { name, avatar }
            } else {
                Reply::Failed("Steam has no public profile for this author".into())
            };
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Saves the raw RGBA pixels of an avatar as a PNG.
pub fn save_avatar(pixels: Vec<u8>, path: &std::path::Path) -> bool {
    image::RgbaImage::from_raw(AVATAR, AVATAR, pixels).is_some_and(|image| image.save(path).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_fit_on_one_line() {
        let request = Request::Query {
            query_type: 12,
            text: "two\nlines".into(),
            tags: vec!["Anime".into()],
            trend_days: None,
            page: 2,
        };
        let line = serde_json::to_string(&request).unwrap();
        assert!(!line.contains('\n'));
        assert!(matches!(serde_json::from_str(&line), Ok(Request::Query { page: 2, .. })));
    }
}
