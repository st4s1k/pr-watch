//! What's new: the CHANGELOG.md sections a page shows. GET /api/whatsnew `?since=<release>` (every release since it, up
//! to the one running), `?at=<release>` (that one) or `?before=<title>` (Earlier releases: the sections after it, a
//! page at a time). The release last shown is the page's look (`whatsNewSeen`), which serve keeps.
use std::collections::HashMap;

use serde_json::{json, Value};

use prw_core::here::Here;
use prw_core::version::Version;

use crate::notes;

/// Earlier releases: this many at a time.
const PAGE: usize = 5;
/// After an update: at most this many.
const SINCE_MOST: usize = 30;

fn tag(entry: &Value) -> Option<&str> {
    entry["version"].as_str()
}

fn title(entry: &Value) -> &str {
    entry["title"].as_str().unwrap_or_default()
}

/// Every section the running version brought since the release `seen` (`v1.2.0`, or a checkout's `v1.2.0+3`), newest
/// first, up to and with the running one (a checkout's "Unreleased" on top too). A `seen` that names no release: the
/// running one's only.
fn since(seen: &str, entries: &[Value], running: &str, app: bool) -> Vec<Value> {
    let Some(low) = Version::lead(seen).and_then(Version::parse) else {
        let own: Vec<Value> = entries
            .iter()
            .filter(|one| tag(one) == Some(running))
            .take(1)
            .cloned()
            .collect();
        return if app && !own.is_empty() {
            own
        } else {
            entries.iter().take(1).cloned().collect()
        };
    };
    let high = Version::parse(running);
    entries
        .iter()
        .filter(|entry| match tag(entry).and_then(Version::parse) {
            None => !app && title(entry) == "Unreleased",
            Some(key) => low < key && high.is_none_or(|high| key <= high),
        })
        .cloned()
        .collect()
}

/// The sections after the one titled `from`, never "Unreleased".
fn before(from: &str, entries: &[Value]) -> Vec<Value> {
    let at = entries
        .iter()
        .position(|one| title(one) == from)
        .map_or(entries.len(), |at| at + 1);
    entries[at..]
        .iter()
        .filter(|one| title(one) != "Unreleased")
        .cloned()
        .collect()
}

/// GET /api/whatsnew `{ok, entries, more}`; `more` says Earlier releases has something after the last entry.
pub fn answer(query: &HashMap<String, String>) -> Value {
    let Some(asked) = ["since", "at", "before"]
        .into_iter()
        .find(|key| query.contains_key(*key))
    else {
        return json!({"ok": false, "entries": [], "more": false, "message": "ask since, at or before"});
    };
    let here = match Here::find() {
        Ok(here) => here,
        Err(why) => {
            return json!({"ok": false, "entries": [], "more": false, "message": why.to_string()})
        }
    };
    let entries = notes::sections(&here.changelog());
    let (running, wanted) = (
        here.version(here.git().ok().as_ref()),
        query[asked].as_str(),
    );
    let (found, most) = match asked {
        "since" => (
            since(wanted, &entries, &running, here.app.is_some()),
            SINCE_MOST,
        ),
        "at" => (
            entries
                .iter()
                .filter(|one| tag(one) == Some(wanted))
                .cloned()
                .collect(),
            1,
        ),
        _ => (before(wanted, &entries), PAGE),
    };
    let shown: Vec<Value> = found.into_iter().take(most).collect();
    let more = shown
        .last()
        .is_some_and(|last| !before(title(last), &entries).is_empty());
    json!({"ok": true, "entries": shown, "more": more})
}
