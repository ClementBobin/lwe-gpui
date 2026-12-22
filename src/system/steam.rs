//! Subscribing and unsubscribing through the Steamworks SDK.
//!
//! The SDK runs in a short-lived helper process (this same binary with `--steam-helper`).
//! While it is initialized, Steam shows Wallpaper Engine as running, and it only removes
//! unsubscribed files once that "game" has quit, so the app itself never initializes it.
//! The helper reports on stdout, one `lwe-steam ...` line per event.

use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::library::APP_ID;
use async_channel::Sender;
use steamworks::{AppId, Client, ItemState, PublishedFileId};

pub const FLAG: &str = "--steam-helper";
const PREFIX: &str = "lwe-steam ";
/// Requests waiting for Steam's answer at the same time.
const IN_FLIGHT: usize = 8;
const POLL: Duration = Duration::from_millis(50);
/// Give up when Steam has not answered anything for this long.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// Time for Steam to mark a new subscription, before a missing mark means it was cancelled.
const SETTLE: Duration = Duration::from_secs(5);
/// Stop watching a download that has not moved for this long (Steam carries on by itself).
const STALL_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Subscribe,
    Unsubscribe,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Subscribe => "subscribe",
            Action::Unsubscribe => "unsubscribe",
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum Event {
    /// Steam answered for one item.
    Done(String, Result<(), String>),
    /// A subscribed item has finished downloading.
    Installed(String),
    /// Nothing more can be done.
    Fatal(String),
}

/// A Workshop id is a non-zero number.
pub fn is_item_id(id: &str) -> bool {
    id.bytes().all(|b| b.is_ascii_digit()) && id.parse::<u64>().is_ok_and(|n| n != 0)
}

fn parse(line: &str) -> Option<Event> {
    let (kind, rest) = line.strip_prefix(PREFIX)?.split_once(' ')?;
    match kind {
        "ok" => Some(Event::Done(rest.to_string(), Ok(()))),
        "failed" => {
            let (id, error) = rest.split_once(' ')?;
            Some(Event::Done(id.to_string(), Err(error.to_string())))
        }
        "installed" => Some(Event::Installed(rest.to_string())),
        "fatal" => Some(Event::Fatal(rest.to_string())),
        _ => None,
    }
}

/// Starts the helper and passes on what it says. Blocking: run it on its own thread.
/// The channel closes when the helper has finished.
pub fn run(action: Action, ids: &[String], events: Sender<Event>) {
    let child = std::env::current_exe().and_then(|exe| {
        Command::new(exe)
            .args([FLAG, action.name()])
            .args(ids)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    });
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            let _ = events.send_blocking(Event::Fatal(format!("Could not start the Steam helper: {error}")));
            return;
        }
    };
    if let Some(stdout) = child.stdout.take() {
        // The Steam library may print lines of its own; `parse` skips them.
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(event) = parse(&line) {
                let _ = events.send_blocking(event);
            }
        }
    }
    match child.wait() {
        Ok(status) if status.success() => {}
        Ok(status) => {
            let _ = events.send_blocking(Event::Fatal(format!("The Steam helper stopped ({status})")));
        }
        Err(error) => {
            let _ = events.send_blocking(Event::Fatal(format!("The Steam helper failed: {error}")));
        }
    }
}

/// The helper's side. Returns false when this process was not started as the helper.
pub fn run_helper_if_asked() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some(FLAG) {
        return false;
    }
    let action = match args.next().as_deref() {
        Some(super::steam_browse::BROWSE) => {
            super::steam_browse::helper();
            return true;
        }
        Some("subscribe") => Action::Subscribe,
        Some("unsubscribe") => Action::Unsubscribe,
        _ => return true,
    };
    helper(action, args.filter(|id| is_item_id(id)).collect());
    true
}

fn helper(action: Action, ids: Vec<String>) {
    let client = match Client::init_app(AppId(APP_ID)) {
        Ok(client) => client,
        Err(error) => {
            let error = error.to_string().replace('\n', " ");
            println!(
                "{PREFIX}fatal Could not connect to Steam: {error}. Start Steam and use an account that owns Wallpaper Engine."
            );
            return;
        }
    };
    let ugc = client.ugc();
    let (answers, received) = mpsc::channel();
    let mut queue: VecDeque<u64> = ids.iter().filter_map(|id| id.parse().ok()).collect();
    let mut waiting: Vec<u64> = Vec::new();
    let mut downloads: Vec<u64> = Vec::new();
    let mut last_answer = Instant::now();

    while !queue.is_empty() || !waiting.is_empty() {
        while waiting.len() < IN_FLIGHT {
            let Some(id) = queue.pop_front() else { break };
            waiting.push(id);
            let answers = answers.clone();
            let answer = move |result: Result<(), steamworks::SteamError>| {
                let _ = answers.send((id, result.map_err(|error| error.to_string())));
            };
            match action {
                Action::Subscribe => ugc.subscribe_item(PublishedFileId(id), answer),
                Action::Unsubscribe => ugc.unsubscribe_item(PublishedFileId(id), answer),
            }
        }
        client.run_callbacks();
        for (id, result) in received.try_iter() {
            last_answer = Instant::now();
            waiting.retain(|&other| other != id);
            match result {
                Ok(()) => {
                    println!("{PREFIX}ok {id}");
                    if action == Action::Subscribe {
                        ugc.download_item(PublishedFileId(id), true);
                        downloads.push(id);
                    }
                }
                Err(error) => println!("{PREFIX}failed {id} {}", error.replace('\n', " ")),
            }
        }
        if last_answer.elapsed() > ANSWER_TIMEOUT {
            for id in waiting.drain(..).chain(queue.drain(..)) {
                println!("{PREFIX}failed {id} Steam did not answer");
            }
        }
        thread::sleep(POLL);
    }

    let started = Instant::now();
    let mut moved = Instant::now();
    let mut progress = 0;
    while !downloads.is_empty() && moved.elapsed() < STALL_TIMEOUT {
        client.run_callbacks();
        downloads.retain(|&id| {
            let state = ugc.item_state(PublishedFileId(id));
            // Unsubscribed in the meantime: it will never arrive.
            if started.elapsed() > SETTLE && !state.contains(ItemState::SUBSCRIBED) {
                return false;
            }
            let busy = ItemState::NEEDS_UPDATE | ItemState::DOWNLOADING | ItemState::DOWNLOAD_PENDING;
            let done = state.contains(ItemState::INSTALLED) && !state.intersects(busy);
            if done {
                println!("{PREFIX}installed {id}");
            }
            !done
        });
        let bytes: u64 =
            downloads.iter().filter_map(|&id| ugc.item_download_info(PublishedFileId(id))).map(|(now, _)| now).sum();
        if bytes != progress {
            progress = bytes;
            moved = Instant::now();
        }
        thread::sleep(POLL * 4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_helper_lines() {
        assert_eq!(parse("lwe-steam ok 12"), Some(Event::Done("12".into(), Ok(()))));
        assert_eq!(
            parse("lwe-steam failed 12 access denied"),
            Some(Event::Done("12".into(), Err("access denied".into())))
        );
        assert_eq!(parse("lwe-steam installed 12"), Some(Event::Installed("12".into())));
        assert_eq!(parse("lwe-steam fatal no Steam"), Some(Event::Fatal("no Steam".into())));
        assert_eq!(parse("Setting breakpad minidump AppID = 431960"), None);
    }

    #[test]
    fn only_numbers_are_item_ids() {
        assert!(is_item_id("3012345678"));
        for bad in ["", "0", "+5", "-5", "abc", "Placeholder 001", "99999999999999999999999"] {
            assert!(!is_item_id(bad), "{bad}");
        }
    }
}
