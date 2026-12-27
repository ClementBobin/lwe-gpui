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
use steamworks::{AppIDs, AppId, Client, PublishedFileId, QueryHandle, SteamId, UGCQueryType, UGCStatisticType, UGCType};

use crate::library::APP_ID;
use crate::types::{QueryKind, Rating, WorkshopItem};

pub const BROWSE: &str = "browse";
const PREFIX: &str = "lwe-steam reply ";
/// Close the helper after this long without a request.
const IDLE: Duration = Duration::from_secs(45);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const PROFILE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize, Debug)]
pub enum Request {
    Query {
        query_type: QueryKind,
        text: String,
        tags: Vec<String>,
        trend_days: Option<u32>,
        page: u32,
    },
    Creator(u64),
    /// The details of one item.
    Item(u64),
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    /// Each item with the address of its preview image.
    Found { items: Vec<(WorkshopItem, Option<String>)>, total: usize },
    Creator { name: String },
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
                if matches!(reply, None | Some(Reply::Failed(_)))
                    && let Some(helper) = helper.take()
                {
                    helper.stop();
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
    let client = match Client::init_app(AppId(APP_ID)) {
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
            Ok(Request::Item(id)) => client
                .ugc()
                .query_item(PublishedFileId(id))
                .map_err(|error| error.to_string())
                .and_then(|query| fetch(&client, query))
                .unwrap_or_else(Reply::Failed),
            Err(error) => Reply::Failed(format!("Bad request: {error}")),
        };
        say(&reply);
    }
}

fn kind_of(query_type: QueryKind) -> UGCQueryType {
    match query_type {
        QueryKind::Popular => UGCQueryType::RankedByVote,
        QueryKind::Newest => UGCQueryType::RankedByPublicationDate,
        QueryKind::Trend => UGCQueryType::RankedByTrend,
        QueryKind::Subscribed => UGCQueryType::RankedByTotalUniqueSubscriptions,
        QueryKind::Updated => UGCQueryType::RankedByLastUpdatedDate,
        QueryKind::TextSearch => UGCQueryType::RankedByTextSearch,
    }
}

fn query(
    client: &Client,
    query_type: QueryKind,
    text: &str,
    tags: &[String],
    trend_days: Option<u32>,
    page: u32,
) -> Result<Reply, String> {
    let mut query = client
        .ugc()
        .query_all(kind_of(query_type), UGCType::Items, AppIDs::ConsumerAppId(AppId(APP_ID)), page.max(1))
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
    fetch(client, query)
}

/// Runs a query and waits for its answer.
fn fetch(client: &Client, query: QueryHandle) -> Result<Reply, String> {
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
    friends.request_user_information(id, true);
    let person = friends.get_friend(id);
    let asked = Instant::now();
    while asked.elapsed() < PROFILE_TIMEOUT {
        client.run_callbacks();
        let name = person.name();
        if !name.is_empty() && name != "[unknown]" {
            return Reply::Creator { name };
        }
        thread::sleep(Duration::from_millis(50));
    }
    Reply::Failed("Steam has no public profile for this author".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_fit_on_one_line() {
        let request = Request::Query {
            query_type: QueryKind::TextSearch,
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
