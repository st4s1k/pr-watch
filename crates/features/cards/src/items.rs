use std::ops::Deref;

use prw_pr::items::{mark_of, DETAIL};
use prw_pr::moves::{CLOSED, WHAT};
use prw_store::door::KeyState;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Map, Value};

pub struct Item {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub word: String,
    pub detail: Value,
    pub said: String,
    pub what: String,
    pub closed: String,
    pub found: String,
}

pub struct Items(Vec<Item>);

impl Deref for Items {
    type Target = [Item];

    fn deref(&self) -> &[Item] {
        &self.0
    }
}

fn holds(item: &Item) -> bool {
    item.kind == "finding" && item.detail["existing"] != true
}

fn open_change(item: &Item) -> bool {
    item.kind == "change" && item.state == "open"
}

fn line(item: &Item) -> Option<Value> {
    let said = |otherwise: &str| {
        if item.said.is_empty() {
            otherwise.to_string()
        } else {
            item.said.clone()
        }
    };
    let (kind, text) = match (mark_of(&item.state), item.state.as_str()) {
        ("done" | "fixed locally", _) => ("fixed", "fixed, checked by the review".to_string()),
        ("not relevant", _) => ("settled", "agreed: not a problem".to_string()),
        ("left as is", _) => (
            "left",
            format!("left as is: {}", said("what stays open was not said")),
        ),
        (_, "your_call") => ("call", format!("your call · {}", said("no agreement"))),
        (_, "agreed") => ("agreed", "your session builds it".to_string()),
        (_, "debating") => ("debating", "debating".to_string()),
        _ => return None,
    };
    let mut one = json!({"kind": kind, "text": text});
    if kind == "call" {
        one["review"] = json!("");
        one["session"] = json!("");
    }
    Some(one)
}

impl Items {
    pub(crate) fn of(conn: &Db, key: &str, listed: &[KeyState]) -> Result<Self, Failure> {
        let prefix = format!("{key}/");
        let kinds = keep::Keep::on(conn).items_of(key)?;
        let rows = listed.iter().filter_map(|item| {
            let id = item.key.strip_prefix(&prefix)?;
            let kind = kinds.iter().find(|(name, _)| name == id)?.1.clone();
            let at = format!("{key}/{id}");
            let note = |kind: &str| keep::Keep::on(conn).note_get(kind, &at).ok().flatten();
            Some(Item {
                id: id.into(),
                kind,
                state: item.state.clone(),
                word: item.word.clone(),
                detail: note(DETAIL)
                    .and_then(|text| serde_json::from_str(&text).ok())
                    .unwrap_or_default(),
                said: note("said").unwrap_or_default(),
                what: note(WHAT).unwrap_or_default(),
                closed: note(CLOSED).unwrap_or_default(),
                found: item.since.clone(),
            })
        });
        Ok(Self(rows.collect()))
    }

    fn findings(&self) -> impl Iterator<Item = &Item> {
        self.iter().filter(|item| item.kind == "finding")
    }

    pub fn any_finding(&self) -> bool {
        self.findings().next().is_some()
    }

    pub fn unsettled(&self) -> u32 {
        let own = self
            .iter()
            .filter(|item| holds(item) && mark_of(&item.state).is_empty());
        u32::try_from(own.count()).unwrap_or(u32::MAX)
    }

    pub fn for_you(&self) -> u32 {
        let own = self
            .iter()
            .filter(|item| holds(item) && item.state == "your_call");
        u32::try_from(own.count()).unwrap_or(0)
    }

    pub fn finding_for_you(&self) -> bool {
        self.findings().any(|item| item.state == "your_call")
    }

    pub fn open_finding_ids(&self) -> Vec<String> {
        self.findings()
            .filter(|item| item.state == "open")
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn calls(&self, since: i64) -> Vec<Value> {
        self.findings()
            .filter(|item| item.state == "your_call")
            .map(|item| {
                let why = if item.said.is_empty() { "no agreement" } else { &item.said };
                json!({"key": format!("call:{}:{}", item.id, since), "id": item.id, "text": format!("{}: {why}", item.id)})
            })
            .collect()
    }

    pub fn changes_alone(&self) -> u32 {
        let rides = |change: &Item| {
            self.findings().any(|finding| {
                change.detail["finding"] == finding.id.as_str()
                    && mark_of(&finding.state).is_empty()
            })
        };
        let alone = self.iter().filter(|item| open_change(item) && !rides(item));
        u32::try_from(alone.count()).unwrap_or(u32::MAX)
    }

    pub fn handed(&self) -> Vec<Value> {
        self.iter()
            .filter(|item| item.kind == "change")
            .map(|item| {
                let pushed = ["pushed", "done"].contains(&item.state.as_str()) && !item.said.is_empty();
                let over = matches!(item.state.as_str(), "left_as_is" | "not_relevant");
                let did = match item.said.as_str() {
                    "" if item.state == "done" => "no note",
                    said => said,
                };
                let done = (item.state != "open" && !over && !did.is_empty())
                    .then(|| json!({"did": did, "pushed": pushed}));
                let closed = match (item.closed.is_empty(), over) {
                    (false, _) => Some(item.closed.clone()),
                    (true, true) => Some(mark_of(&item.state).to_string()),
                    (true, false) => None,
                };
                let said = |name: &str| item.detail[name].as_str().unwrap_or_default().to_string();
                json!({
                    "id": item.id, "closed": closed, "what": item.what, "why": said("why"), "by": said("by"),
                    "finding": said("finding"), "at": item.found, "done": done,
                })
            })
            .collect()
    }

    pub fn settle(&self, pic: &prw_pr::picture::Picture) -> Value {
        let lines: Map<String, Value> = self
            .findings()
            .filter_map(|item| Some((item.id.clone(), line(item)?)))
            .collect();
        let elsewhere =
            pic.teammate_comments > 0 || pic.main_diff.conflicts || self.iter().any(open_change);
        let fixed = self
            .findings()
            .filter(|item| item.state == "fixed_locally")
            .count();
        let agreed = self.findings().all(|item| !mark_of(&item.state).is_empty())
            && self
                .findings()
                .any(|item| mark_of(&item.state) == "fixed locally");
        let top = if !agreed || elsewhere {
            String::new()
        } else if !pic.staged.fixes && fixed > 0 {
            format!("Not ready · {fixed} left")
        } else if !pic.staged.hold_push {
            "all agreed · PR Watch pushes it".to_string()
        } else {
            "all agreed · ready to push".to_string()
        };
        json!({"findings": lines, "top": top})
    }

    pub fn listed(&self) -> Vec<Value> {
        self.findings()
            .map(|item| {
                let said = |name: &str| item.detail[name].clone();
                json!({
                    "id": item.id, "title": said("title"), "file": said("file"), "line": said("line"), "where": said("where"),
                    "problem": said("problem"), "fix": said("fix"), "fallback": said("fallback"), "stays": said("stays"), "severity": said("severity"), "ac": said("ac"), "existing": said("existing"),
                    "state": item.state, "mark": mark_of(&item.state), "why": item.said,
                })
            })
            .collect()
    }

    pub fn fixed(&self) -> Vec<Value> {
        self.findings()
            .filter(|item| ["done", "fixed locally"].contains(&mark_of(&item.state)))
            .map(|item| {
                let said = |name: &str| item.detail[name].clone();
                json!({"id": item.id, "file": said("file"), "line": said("line"), "problem": said("problem")})
            })
            .collect()
    }

    pub fn comments(&self) -> usize {
        self.iter().filter(|item| item.kind == "comment").count()
    }
}
