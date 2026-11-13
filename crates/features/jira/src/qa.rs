//! `prw jira qa <KEY> <file> [--dry-run]`: the QA note. The file holds what a tester does ("No: <why>" while nothing can
//! be tested, else numbered steps); PR Watch puts it under the For QA heading of the story's one status comment, in
//! place (it replaces the story's whole For QA part), and leaves every other part as it is. Only the session of the
//! story's last merge writes it: the gate is `prw_tickets::qa_waits`, before this runs. The story is the ticket's parent, else the ticket itself. A story with
//! no status comment gets nothing (the session's first PR posts it).
use std::fs;

use prw_core::jira::adf;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

use crate::comment::OWN;
use crate::mention::Mentions;
use crate::status::status_comment;
use crate::{failure, open};

pub(crate) const HEADING: &str = "For QA";

fn is_heading(node: &Value) -> bool {
    node["type"] == "heading"
}

/// `doc`'s nodes with what follows its For QA heading (up to the next heading) replaced by `note`; the heading is
/// added at the end when the comment has none.
fn with_note(doc: &Value, note: Vec<Value>) -> Vec<Value> {
    let mut nodes = doc["content"].as_array().cloned().unwrap_or_default();
    let at = nodes
        .iter()
        .position(|node| is_heading(node) && adf::plain(node).trim().eq_ignore_ascii_case(HEADING));
    let Some(at) = at else {
        nodes.extend(
            adf::to_adf(&format!("#### {HEADING}"))["content"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        );
        nodes.extend(note);
        return nodes;
    };
    let end = nodes[at + 1..]
        .iter()
        .position(is_heading)
        .map_or(nodes.len(), |next| at + 1 + next);
    nodes.splice(at + 1..end, note);
    nodes
}

pub fn run(state_dir: &StateDir, args: &Args, key: &str, file: &str) -> Reply {
    let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
    let mut note = adf::to_adf(&text);
    let jira = open(state_dir)?;
    Mentions::of(&jira).fill(&mut note)?;
    let note = note["content"].as_array().cloned().unwrap_or_default();
    let story = jira
        .get(&format!("/rest/api/3/issue/{key}?fields=parent"))
        .map_err(failure)?["fields"]["parent"]["key"]
        .as_str()
        .unwrap_or(key)
        .to_string();
    let found = status_comment(&jira, &story).map_err(failure)?;
    let Some(comment) = found else {
        return Err(refused(format!(
            "{story} has no status comment yet: post it with `prw jira comment` first"
        )));
    };
    let id = comment["id"].as_str().unwrap_or_default();
    let body = json!({"type": "doc", "version": 1, "content": with_note(&comment["body"], note)});
    if args.has("--dry-run") {
        return Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&body).unwrap_or_default()
        ));
    }
    jira.put(
        &format!("/rest/api/3/issue/{story}/comment/{id}"),
        &json!({"body": body}),
    )
    .map_err(failure)?;
    let mut conn = store::open(&state_dir.db()).map_err(usage)?;
    keep::note_put(&mut conn, OWN, &format!("{story} {id}"), "1")?;
    Ok(format!(
        "200 {id} {}/browse/{story}?focusedCommentId={id}\n",
        jira.site()
    ))
}
