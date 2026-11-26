use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{json, Value};

use crate::config::Config;
use crate::facts::{text, Facts};
use crate::jira::{asked, stamps_differ};
use crate::real::Real;
use crate::Error;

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

pub fn sync_due(
    kept: &BTreeMap<String, String>,
    tried: Option<&BTreeMap<String, String>>,
    own: &BTreeMap<String, String>,
) -> bool {
    stamps_differ(kept, own) && stamps_differ(tried.unwrap_or(&BTreeMap::new()), own)
}

pub struct Ask {
    story: String,
    keys: Vec<String>,
    linked: BTreeSet<String>,
    card: BTreeMap<String, String>,
    stamps: Option<BTreeMap<String, String>>,
    kept: Option<BTreeMap<String, String>>,
    tried: Option<BTreeMap<String, String>>,
}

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

pub(crate) fn word(config: &Config, folder: &str, ask: &str) -> Result<String, Error> {
    let ask = Ask::of(&asked(ask)?).ok_or(Error::WrongCall)?;
    let real = Real::open(config)?;
    let said = probed(&real, Path::new(folder), &ask)
        .unwrap_or_else(|why| json!({"ok": false, "why": why.to_string()}));
    Ok(format!("{said}\n"))
}

#[cfg(test)]
#[path = "tests/jirasync.rs"]
mod tests;
