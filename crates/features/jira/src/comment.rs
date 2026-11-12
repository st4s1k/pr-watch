//! `prw jira comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run]`: a small markdown file posted (or
//! edited in place) as a comment in Atlassian document format. A status comment's State column is read from GitHub
//! first (states.rs). Each comment posted or edited is kept as a (key, id) row, so the private review's ticket-change
//! check skips PR Watch's own comments.
use std::fs;

use prw_core::jira::{adf, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Args, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::mention::Mentions;
use crate::status::comments;
use crate::{failure, open, states};

pub const OWN: &str = "jira-own";

fn pretty(value: &Value) -> String {
    format!(
        "{}\n",
        serde_json::to_string_pretty(value).unwrap_or_default()
    )
}

/// Jira threads comments one level deep: a reply goes under the thread's first comment.
fn thread_root(jira: &Jira, key: &str, id: &str) -> Result<i64, prw_core::wire::Failure> {
    let target = jira
        .get(&format!("/rest/api/3/issue/{key}/comment/{id}"))
        .map_err(failure)?;
    let number = |value: &Value| {
        value
            .as_str()
            .and_then(|text| text.parse().ok())
            .or_else(|| value.as_i64())
    };
    number(&target["parentId"])
        .or_else(|| number(&target["id"]))
        .ok_or_else(|| usage(format!("Jira did not say which comment {id} is")))
}

/// The id of a comment of yours on `key` with the same words as `body`: a repeat posts nothing.
fn posted_already(
    jira: &Jira,
    key: &str,
    body: &Value,
) -> Result<Option<String>, prw_core::wire::Failure> {
    let me = jira.get("/rest/api/3/myself").map_err(failure)?;
    let words = adf::plain(body);
    Ok(comments(jira, key)
        .map_err(failure)?
        .iter()
        .find(|one| {
            one["author"]["accountId"] == me["accountId"]
                && adf::plain(&one["body"]).trim() == words.trim()
        })
        .and_then(|one| one["id"].as_str().map(String::from)))
}

pub fn run(state_dir: &StateDir, args: &Args, key: &str, file: &str) -> Reply {
    let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
    let mut body = adf::to_adf(&states::fill(&text));
    let (update, reply_to) = (args.flag("--update"), args.flag("--reply-to"));
    if args.has("--dry-run") && reply_to.is_none() && !Mentions::asked(&body) {
        return Ok(pretty(&body));
    }
    let jira = open(state_dir)?;
    Mentions::of(&jira).fill(&mut body)?;
    let mut payload = json!({"body": body});
    if let Some(target) = reply_to {
        payload["parentId"] = json!(thread_root(&jira, key, target)?);
    }
    if args.has("--dry-run") {
        return Ok(pretty(if reply_to.is_some() { &payload } else { &body }));
    }
    if update.is_none() {
        if let Some(id) = posted_already(&jira, key, &body)? {
            return Ok(format!(
                "Already there {id} {}/browse/{key}?focusedCommentId={id}\n",
                jira.site()
            ));
        }
    }
    let path = format!(
        "/rest/api/3/issue/{key}/comment{}",
        update.map_or(String::new(), |id| format!("/{id}"))
    );
    let said = if update.is_some() {
        jira.put(&path, &payload)
    } else {
        jira.post(&path, &payload)
    }
    .map_err(failure)?;
    let id = said["id"]
        .as_str()
        .map(String::from)
        .or_else(|| update.map(String::from))
        .unwrap_or_default();
    let mut conn = store::open(&state_dir.db()).map_err(usage)?;
    keep::note_put(&mut conn, OWN, &format!("{key} {id}"), "1")?;
    let thread = said["parentId"]
        .as_str()
        .map_or(String::new(), |parent| format!(" in thread {parent}"));
    Ok(format!(
        "200 {id} {}/browse/{key}?focusedCommentId={id}{thread}\n",
        jira.site()
    ))
}
