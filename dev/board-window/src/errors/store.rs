use crate::cmds::livestream::truthy;
use jiff::Zoned;
use serde_json::{json, Map, Value};
use std::ops::Deref;

pub type Entry = Map<String, Value>;

pub const KINDS: [&str; 6] = ["bug", "already", "back", "network", "known", "other"];
pub const QUEUED: [&str; 2] = ["bug", "back"];
pub const KEEP: usize = 200;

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
    pub fn at(now: &Zoned) -> String {
        now.strftime("%Y-%m-%dT%H:%M:%S").to_string()
    }

    pub fn said(v: Option<&Value>) -> String {
        match v {
            None => "undefined".into(),
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
        }
    }

    pub fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Array(_) | Value::Object(_), _) => false,
            _ => a == b,
        }
    }

    pub fn or_null(v: Option<&Value>) -> Value {
        v.cloned().unwrap_or(Value::Null)
    }

    pub fn entries_of(found: &Value) -> Vec<Entry> {
        found.as_array().map_or(vec![], |list| {
            list.iter().filter_map(Value::as_object).cloned().collect()
        })
    }

    pub fn kept(entries: &[Entry]) -> &[Entry] {
        &entries[entries.len().saturating_sub(KEEP)..]
    }

    pub fn since(r: &Entry) -> Value {
        Self::or_null(if truthy(r.get("failingSince")) {
            r.get("failingSince")
        } else {
            r.get("firstSeen")
        })
    }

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
            for k in ["untaken", "why", "outcome"] {
                e.insert(k.into(), Value::Null);
            }
        }
    }

    pub fn newest(&self, i: &str) -> Option<usize> {
        self.0
            .iter()
            .rposition(|e| e.get("id").and_then(Value::as_str) == Some(i))
    }

    pub fn newest_mut(&mut self, i: &str) -> Option<&mut Entry> {
        let place = self.newest(i)?;
        Some(&mut self.0[place])
    }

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
        e.insert("why".into(), Value::Null);
        true
    }

    pub fn pending(&self) -> Vec<String> {
        let open = self
            .0
            .iter()
            .filter(|e| !truthy(e.get("outcome")) && !truthy(e.get("untaken")));
        open.filter_map(|e| e.get("id").and_then(Value::as_str))
            .map(String::from)
            .collect()
    }

    pub fn give_back(&mut self, ids: &[String], now: &Zoned, why: Option<&str>) {
        let reason = why
            .filter(|s| !s.is_empty())
            .map_or(Value::Null, |s| json!(s));
        for i in ids {
            if let Some(e) = self.newest_mut(i).filter(|e| !truthy(e.get("outcome"))) {
                e.insert("untaken".into(), json!(Self::at(now)));
                e.insert("why".into(), reason.clone());
            }
        }
    }

    pub fn gone(&mut self, still_open: &[Value], now: &Zoned) -> bool {
        let mut found = false;
        for e in &mut self.0 {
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

    pub fn clear_shown(&mut self, ids: &[String]) -> usize {
        let before = self.0.len();
        self.0.retain(|e| {
            let entry_id = e.get("id").and_then(Value::as_str);
            let since = e
                .get("failingSince")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let matched = entry_id.is_some_and(|id| {
                ids.iter().any(|arg| match arg.split_once('@') {
                    Some((want_id, want_since)) => id == want_id && since == want_since,
                    None => id == arg,
                })
            });
            !(matched && truthy(e.get("outcome")))
        });
        before - self.0.len()
    }
}
