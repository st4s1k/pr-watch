//! The items of a PR as its card keeps them: a finding, a comment, a handed change or a failing check, and what the
//! card says of each (what waits for your decision, where each finding's debate stands, the changes handed to the fix
//! session).
use std::ops::Deref;

use prw_core::door::KeyState;
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::items::{mark_of, DETAIL};
use prw_pr::moves::{CLOSED, WHAT};
use serde_json::{json, Map, Value};

/// One item of a PR: a finding, a comment, a handed change or a failing check.
pub struct Item {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub word: String,
    /// A finding: where it is, its point, problem and fix (what the private review wrote); null for the rest.
    pub detail: Value,
    /// The one line you or its session said about it.
    pub said: String,
    /// A handed change: what it asks (the note `change`); empty for the rest.
    pub what: String,
    /// A handed change that needs no answer: why ("replaced by h3", "done in <sha>"); empty while it is open.
    pub closed: String,
    /// When the item was found (a stamp).
    pub found: String,
}

/// The items of one PR, in the order they were found.
pub struct Items(Vec<Item>);

impl Deref for Items {
    type Target = [Item];

    fn deref(&self) -> &[Item] {
        &self.0
    }
}

/// A finding that holds the merge and the approval: any but one Already there (on a line the PR did not change).
fn holds(item: &Item) -> bool {
    item.kind == "finding" && item.detail["existing"] != true
}

fn open_change(item: &Item) -> bool {
    item.kind == "change" && item.state == "open"
}

/// A finding's line on its card: the kind the page colours it by, and its words; none while it is still open.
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
    /// The items of the PR `key`, out of `listed` (every kept item of every PR).
    pub(crate) fn of(conn: &Connection, key: &str, listed: &[KeyState]) -> Result<Self, Failure> {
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

    /// The review's own findings with no mark (open, asked, debating, agreed, your call): the merge waits on each.
    pub fn unsettled(&self) -> u32 {
        let own = self
            .iter()
            .filter(|item| holds(item) && mark_of(&item.state).is_empty());
        u32::try_from(own.count()).unwrap_or(u32::MAX)
    }

    /// The review's findings gone to you, which hold the merge.
    pub fn for_you(&self) -> u32 {
        let own = self
            .iter()
            .filter(|item| holds(item) && item.state == "your_call");
        u32::try_from(own.count()).unwrap_or(0)
    }

    /// A finding of the review went to you: it waits for your pick.
    pub fn finding_for_you(&self) -> bool {
        self.findings().any(|item| item.state == "your_call")
    }

    /// The ids of the review's findings in the state `open`: the ones the hook of a Claude of yours names.
    pub fn open_finding_ids(&self) -> Vec<String> {
        self.findings()
            .filter(|item| item.state == "open")
            .map(|item| item.id.clone())
            .collect()
    }

    /// `[{key, id, text}]`: the findings gone to you; `since` is the card's stay in its state.
    pub fn calls(&self, since: i64) -> Vec<Value> {
        self.findings()
            .filter(|item| item.state == "your_call")
            .map(|item| {
                let why = if item.said.is_empty() { "no agreement" } else { &item.said };
                json!({"key": format!("call:{}:{}", item.id, since), "id": item.id, "text": format!("{}: {why}", item.id)})
            })
            .collect()
    }

    /// The changes handed to the fix session (`prw change`), in the order handed; `done` once the fix session said so.
    pub fn handed(&self) -> Vec<Value> {
        self.iter()
            .filter(|item| item.kind == "change")
            .map(|item| {
                let pushed = ["pushed", "done"].contains(&item.state.as_str());
                let over = matches!(item.state.as_str(), "left_as_is" | "not_relevant");
                let done = (item.state != "open" && !over && !item.said.is_empty())
                    .then(|| json!({"did": item.said, "pushed": pushed}));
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

    /// `{findings: {id: line}, top}`: the first line of the card, once every finding is marked and none is open
    /// elsewhere (a teammate's comment, a conflict, a handed change). With a fix staged it says "all agreed · ready to
    /// push", or "all agreed · PR Watch pushes it" when Auto-push is on; with a finding fixed locally and nothing
    /// staged it says "Not ready · N left". Auto-push is on when neither its switch nor the global one holds pushes.
    pub fn settle(&self, pic: &prw_pr::picture::Picture) -> Value {
        let lines: Map<String, Value> = self
            .findings()
            .filter_map(|item| Some((item.id.clone(), line(item)?)))
            .collect();
        let elsewhere = pic.teammate_comments > 0 || pic.conflicts || self.iter().any(open_change);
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
        } else if !pic.staged_fixes && fixed > 0 {
            format!("Not ready · {fixed} left")
        } else if !pic.hold_push {
            "all agreed · PR Watch pushes it".to_string()
        } else {
            "all agreed · ready to push".to_string()
        };
        json!({"findings": lines, "top": top})
    }

    /// The findings as the card lists them: what the private review wrote, and your mark in the box's words.
    pub fn listed(&self) -> Vec<Value> {
        self.findings()
            .map(|item| {
                let said = |name: &str| item.detail[name].clone();
                json!({
                    "id": item.id, "title": said("title"), "file": said("file"), "line": said("line"), "where": said("where"),
                    "problem": said("problem"), "fix": said("fix"), "severity": said("severity"), "ac": said("ac"), "existing": said("existing"),
                    "state": item.state, "mark": mark_of(&item.state), "why": item.said,
                })
            })
            .collect()
    }

    /// The findings fixed, done or fixed locally.
    pub fn fixed(&self) -> Vec<Value> {
        self.findings()
            .filter(|item| ["done", "fixed locally"].contains(&mark_of(&item.state)))
            .map(|item| {
                let said = |name: &str| item.detail[name].clone();
                json!({"id": item.id, "file": said("file"), "line": said("line"), "problem": said("problem")})
            })
            .collect()
    }

    /// How many items are teammates' comments.
    pub fn comments(&self) -> usize {
        self.iter().filter(|item| item.kind == "comment").count()
    }
}
