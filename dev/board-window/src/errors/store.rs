// What became of the error records the triage took (state/errors.json): the maintainer, 2026-10-06: "I wanna see errors acked
// in devboard and the status of their processing, and I want to be able to purge ... those that have been processed".
// `errorwatch` writes it under its lock (world.rs); the devboard reads it (reader/errors.rs). Twin of runner/ts/errorstore.ts,
// which is gone.
//
// Each entry: the record as taken (id, severity, source, message, detail, link, failingSince, and the PR Watch version it
// happened on: cameback.rs), when (taken), when it was given back (untaken: the triage did not finish), what the triage decided
// (outcome: {kind, text, title, at}, for "back" also the fix that did not hold: {fix, fixedIn, commit}; null until then), its
// lane (a runner's own error: tools) and when the dev chat was told (toldDev). A record that fails again is a new entry.
// Pure: the entries come in and are changed in place. The values are compared as node compared them.
use crate::cmds::livestream::{truthy, words};
use crate::queue::checks::Checks;
use jiff::Zoned;
use serde_json::{json, Map, Value};
use std::ops::Deref;

pub type Entry = Map<String, Value>;

pub const KINDS: [&str; 6] = ["bug", "already", "back", "network", "known", "other"]; // the triage's; "gone": PR Watch closed it first
pub const QUEUED: [&str; 2] = ["bug", "back"]; // the kinds that queued an item, followed in queue.log
pub const KEEP: usize = 200; // entries kept, the newest

/// The entries of state/errors.json, oldest first. Read through `Deref` as a slice; changed only by its own methods
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store(Vec<Entry>);

impl From<Vec<Entry>> for Store {
    fn from(entries: Vec<Entry>) -> Store {
        Store(entries)
    }
}

impl Deref for Store {
    type Target = [Entry];

    fn deref(&self) -> &[Entry] {
        &self.0
    }
}

impl Store {
    /// A time as the runners write one, to the second
    pub fn at(now: &Zoned) -> String {
        now.strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    /// A value as JavaScript puts it in a text: a text as it is, "null", "undefined" for none, a number or flag as written
    pub fn said(v: Option<&Value>) -> String {
        match v {
            None => "undefined".into(),
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
        }
    }

    /// JavaScript's ===: two texts, numbers, flags or nulls that are the same; a list or a record never
    pub fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Array(_) | Value::Object(_), _) => false,
            _ => a == b,
        }
    }

    /// The field, null when it is not there (JavaScript's `?? null`)
    pub fn or_null(v: Option<&Value>) -> Value {
        v.cloned().unwrap_or(Value::Null)
    }

    /// The entries kept of a store's JSON: its records, none when it is no list
    pub fn entries_of(found: &Value) -> Vec<Entry> {
        found.as_array().map_or(vec![], |list| {
            list.iter().filter_map(Value::as_object).cloned().collect()
        })
    }

    /// What a save keeps: the newest `KEEP`
    pub fn kept(entries: &[Entry]) -> &[Entry] {
        &entries[entries.len().saturating_sub(KEEP)..]
    }

    /// Since when a record fails: failingSince, else firstSeen
    pub fn since(r: &Entry) -> Value {
        Self::or_null(if truthy(r.get("failingSince")) {
            r.get("failingSince")
        } else {
            r.get("firstSeen")
        })
    }

    /// The one line the dev chat hears about a record once the triage decided it: what failed, what became of it
    pub fn dev_line(e: &Entry) -> String {
        let none = Map::new();
        let o = e.get("outcome").and_then(Value::as_object).unwrap_or(&none);
        let first = |keys: [&str; 2]| {
            keys.iter()
                .filter_map(|k| o.get(*k))
                .find(|v| !v.is_null())
                .map_or(String::new(), |v| Self::said(Some(v)))
        };
        let title = Checks::cut(&words(&first(["title", "text"])), 60);
        let done = match o.get("kind").and_then(Value::as_str) {
            Some("bug") => format!(
                "Queued: {} \"{title}\".",
                if e.get("lane").and_then(Value::as_str) == Some("tools") {
                    "tools bug"
                } else {
                    "bug"
                }
            ),
            Some("already") => format!("Already queued: \"{title}\"."),
            Some("back") => format!("Came back: \"{title}\"."),
            Some("network") => "Network drop, nothing queued.".to_string(),
            _ => format!(
                "Not queued: {}.",
                Checks::cut(&words(&first(["text", "kind"])), 100)
            ),
        };
        let message = e
            .get("message")
            .filter(|m| !m.is_null())
            .map_or(String::new(), |m| Self::said(Some(m)));
        format!(
            "Error: {}: {}. {done}",
            Self::said(e.get("source")),
            Checks::cut(&words(&message), 100)
        )
    }

    /// The records just taken: a new entry each, or the same failure taken again (given back before) made fresh
    pub fn remember(&mut self, records: &[Value], now: &Zoned) {
        for r in records.iter().filter_map(Value::as_object) {
            let id = Self::or_null(r.get("id"));
            let found = self.0.iter().position(|x| {
                x.get("id").is_some_and(|i| Self::same(i, &id))
                    && Self::same(&Self::or_null(x.get("failingSince")), &Self::since(r))
            });
            let at_place = found.unwrap_or_else(|| {
                self.0
                    .push(Map::from_iter([("id".to_string(), id.clone())]));
                self.0.len() - 1
            });
            let e = &mut self.0[at_place];
            for k in [
                "severity", "source", "message", "detail", "link", "version", "lane",
            ] {
                e.insert(k.into(), Self::or_null(r.get(k)));
            }
            e.insert("failingSince".into(), Self::since(r));
            e.insert("taken".into(), json!(Self::at(now)));
            for k in ["untaken", "outcome", "toldDev"] {
                e.insert(k.into(), Value::Null);
            }
        }
    }

    /// The place of record `i`'s newest entry
    pub fn newest(&self, i: &str) -> Option<usize> {
        self.0
            .iter()
            .rposition(|e| e.get("id").and_then(Value::as_str) == Some(i))
    }

    /// Record `i`'s newest entry, to change
    pub fn newest_mut(&mut self, i: &str) -> Option<&mut Entry> {
        let place = self.newest(i)?;
        Some(&mut self.0[place])
    }

    /// The triage's word on record `i` (`more`: a "back"'s fix): false when no entry has that id
    pub fn decide(&mut self, i: &str, kind: &str, text: &str, now: &Zoned, more: Entry) -> bool {
        let Some(e) = self.newest_mut(i) else {
            return false;
        };
        let title = if QUEUED.contains(&kind) || kind == "already" {
            json!(text)
        } else {
            Value::Null
        };
        let mut outcome = Map::from_iter([
            ("kind".to_string(), json!(kind)),
            ("text".to_string(), json!(text)),
            ("title".to_string(), title),
            ("at".to_string(), json!(Self::at(now))),
        ]);
        outcome.extend(more);
        e.insert("outcome".into(), Value::Object(outcome));
        e.insert("untaken".into(), Value::Null);
        true
    }

    /// The ids taken and not settled: no outcome, not given back
    pub fn pending(&self) -> Vec<String> {
        let open = self
            .0
            .iter()
            .filter(|e| !truthy(e.get("outcome")) && !truthy(e.get("untaken")));
        open.filter_map(|e| e.get("id").and_then(Value::as_str))
            .map(String::from)
            .collect()
    }

    pub fn give_back(&mut self, ids: &[String], now: &Zoned) {
        for i in ids {
            if let Some(e) = self.newest_mut(i).filter(|e| !truthy(e.get("outcome"))) {
                e.insert("untaken".into(), json!(Self::at(now)));
            }
        }
    }

    /// Given back, then closed in PR Watch (recovered, or acknowledged by hand) before a triage took it again: it never comes
    /// again, so it is settled here. True when one was. `still_open`: the ids of the records open now
    pub fn gone(&mut self, still_open: &[Value], now: &Zoned) -> bool {
        let mut found = false;
        for e in self.0.iter_mut() {
            let open = e
                .get("id")
                .is_some_and(|id| still_open.iter().any(|i| Self::same(i, id)));
            if truthy(e.get("untaken")) && !truthy(e.get("outcome")) && !open {
                e.insert("outcome".into(), json!({"kind": "gone", "text": "closed in PR Watch before the triage", "title": null, "at": Self::at(now)}));
                found = true;
            }
        }
        found
    }

    /// Records `ids`' decided entries out of the store, on the board's word that they are finished; how many
    pub fn clear_shown(&mut self, ids: &[String]) -> usize {
        let before = self.0.len();
        self.0.retain(|e| {
            !(e.get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| ids.iter().any(|i| i == id))
                && truthy(e.get("outcome")))
        });
        before - self.0.len()
    }
}
