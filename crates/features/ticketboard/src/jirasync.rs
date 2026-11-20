//! The Jira card's change probe, and when the story's exports need a new save. One search asks Jira the `updated` of the
//! card's tickets and of the story's subtasks, never from the cache; a save (`prw jira sync`) is due when the story's own
//! tickets changed, not a linked one (the maintainer, 2026-11-05: "I don't want that 2 min sync is not fast enough, if
//! you can optimize, please do"). The timer, the backoff and the 4-minute full read stay in the plugin's hooks.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prw_core::action::ticketboard_usage;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Reply};
use serde_json::{json, Value};

use crate::facts::{text, Facts};
use crate::jira::{asked, stamps_differ};
use crate::real::Real;
use crate::Error;

/// The probe's times without the card's linked tickets: a new subtask (not on the card yet) still counts as the story's.
pub fn own_stamps(
    linked: &BTreeSet<String>,
    stamps: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mine = |(key, _): &(&String, &String)| !linked.contains(*key);
    stamps
        .iter()
        .filter(mine)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// A save is due when the times differ from the last save, and from the last try (a failed save waits for the next
/// change).
pub fn sync_due(
    kept: &BTreeMap<String, String>,
    tried: Option<&BTreeMap<String, String>>,
    own: &BTreeMap<String, String>,
) -> bool {
    stamps_differ(kept, own) && stamps_differ(tried.unwrap_or(&BTreeMap::new()), own)
}

/// What the plugin asks of the probe: the card prw gave it, and what it remembers.
pub struct Ask {
    story: String,
    keys: Vec<String>,
    linked: BTreeSet<String>,
    card: BTreeMap<String, String>,
    stamps: Option<BTreeMap<String, String>>,
    kept: Option<BTreeMap<String, String>>,
    tried: Option<BTreeMap<String, String>>,
}

/// A list of times by key; none for anything but an object.
pub fn times(v: &Value) -> Option<BTreeMap<String, String>> {
    let object = v.as_object()?;
    Some(
        object
            .iter()
            .map(|(k, t)| (k.clone(), t.as_str().unwrap_or_default().to_string()))
            .collect(),
    )
}

impl Ask {
    /// `{"card": <the card>, "stamps": {..}|null, "kept": {..}|null, "tried": {..}|null}`; none when the card has no
    /// story row.
    pub fn of(v: &Value) -> Option<Ask> {
        let rows = v["card"]["tickets"].as_array()?;
        let story = rows.iter().find(|t| t["rel"] == "story")?;
        let keys: Vec<String> = rows.iter().map(|t| text(t, "key")).collect();
        let linked = rows
            .iter()
            .filter(|t| t["rel"] == "linked")
            .map(|t| text(t, "key"));
        let shown = |t: &Value| (text(t, "key"), text(t, "updated"));
        Some(Ask {
            story: text(story, "key"),
            keys,
            linked: linked.collect(),
            card: rows.iter().map(shown).collect(),
            stamps: times(&v["stamps"]),
            kept: times(&v["kept"]),
            tried: times(&v["tried"]),
        })
    }
}

fn map_json(map: &BTreeMap<String, String>) -> Value {
    json!(map)
}

/// One probe: Jira's times now (`seen`), the story's own among them (`own`), and whether the plugin must read the card
/// again (`changed`). A save is made when due (`sync` is "saved" or "failed"), else `sync` is "none". Err is why Jira did
/// not answer.
pub fn probed(facts: &dyn Facts, cwd: &Path, ask: &Ask) -> Result<Value, Error> {
    let seen = facts.jira_probe(&ask.keys, &ask.story)?;
    let own = own_stamps(&ask.linked, &seen);
    let own_card = own_stamps(&ask.linked, &ask.card);
    let kept = ask.kept.as_ref().unwrap_or(&own_card);
    let (sync, changed) = if sync_due(kept, ask.tried.as_ref(), &own) {
        let saved = facts.jira_sync(&ask.story, cwd);
        (if saved { "saved" } else { "failed" }, true)
    } else {
        let known = ask.stamps.as_ref().unwrap_or(&ask.card);
        ("none", stamps_differ(known, &seen))
    };
    Ok(
        json!({"ok": true, "seen": map_json(&seen), "own": map_json(&own), "sync": sync, "changed": changed}),
    )
}

/// `prw ticketboard jira-probe <folder> <ask>`, ask `{"card": <the card>, "stamps": {..}|null, "kept": {..}|null,
/// "tried": {..}|null}`: what Jira says now, a save when one is due, and whether the card must be read again.
pub(crate) fn word(state_dir: &StateDir, folder: &str, ask: &str) -> Reply {
    let ask = Ask::of(&asked(ask)?).ok_or_else(ticketboard_usage)?;
    let real = Real::open(state_dir).map_err(|why| usage(why.to_string()))?;
    let said = probed(&real, Path::new(folder), &ask)
        .unwrap_or_else(|why| json!({"ok": false, "why": why.to_string()}));
    Ok(format!("{said}\n"))
}

#[cfg(test)]
#[path = "tests/jirasync.rs"]
mod tests;
