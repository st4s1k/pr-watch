use std::collections::HashMap;

use serde_json::{json, Value};

use prw_core::here::Here;
use prw_core::version::Version;

use crate::notes::Notes;

const PAGE: usize = 5;
const SINCE_MOST: usize = 30;

pub struct WhatsNew {
    entries: Vec<Value>,
}

impl WhatsNew {
    fn tag(entry: &Value) -> Option<&str> {
        entry["version"].as_str()
    }

    fn title(entry: &Value) -> &str {
        entry["title"].as_str().unwrap_or_default()
    }

    fn since(&self, seen: &str, running: &str, app: bool) -> Vec<Value> {
        let entries = &self.entries;
        let Some(low) = Version::lead(seen).and_then(Version::parse) else {
            let own: Vec<Value> = entries
                .iter()
                .filter(|one| Self::tag(one) == Some(running))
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
            .filter(|entry| match Self::tag(entry).and_then(Version::parse) {
                None => !app && Self::title(entry) == "Unreleased",
                Some(key) => low < key && high.is_none_or(|high| key <= high),
            })
            .cloned()
            .collect()
    }

    fn before(&self, from: &str) -> Vec<Value> {
        let at = self
            .entries
            .iter()
            .position(|one| Self::title(one) == from)
            .map_or(self.entries.len(), |at| at + 1);
        self.entries[at..]
            .iter()
            .filter(|one| Self::title(one) != "Unreleased")
            .cloned()
            .collect()
    }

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
        let all = WhatsNew {
            entries: Notes(&here.changelog()).sections(),
        };
        let (running, wanted) = (
            here.version(here.git().ok().as_ref()),
            query[asked].as_str(),
        );
        let (found, most) = match asked {
            "since" => (all.since(wanted, &running, here.app.is_some()), SINCE_MOST),
            "at" => (
                all.entries
                    .iter()
                    .filter(|one| Self::tag(one) == Some(wanted))
                    .cloned()
                    .collect(),
                1,
            ),
            _ => (all.before(wanted), PAGE),
        };
        let shown: Vec<Value> = found.into_iter().take(most).collect();
        let more = shown
            .last()
            .is_some_and(|last| !all.before(Self::title(last)).is_empty());
        json!({"ok": true, "entries": shown, "more": more})
    }
}
