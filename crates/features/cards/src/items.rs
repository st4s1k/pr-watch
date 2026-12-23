use std::collections::BTreeMap;
use std::ops::Deref;

use prw_pr::items::{mark_of, DETAIL};
use prw_pr::moves::{CLOSED, WHAT};
use prw_store::door::KeyState;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDetail {
    pub title: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub area: Option<String>,
    pub problem: Option<String>,
    pub fix: Option<String>,
    pub fallback: Option<String>,
    pub stays: Option<String>,
    pub severity: Option<String>,
    pub ac: Option<String>,
    pub existing: Option<bool>,
    pub why: String,
    pub by: String,
    pub finding: String,
}

impl ItemDetail {
    fn from_json(text: &str) -> Self {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        let text_of = |name: &str| value[name].as_str().map(str::to_string);
        Self {
            title: text_of("title"),
            file: text_of("file"),
            line: value["line"]
                .as_u64()
                .and_then(|line| u32::try_from(line).ok()),
            area: text_of("where"),
            problem: text_of("problem"),
            fix: text_of("fix"),
            fallback: text_of("fallback"),
            stays: text_of("stays"),
            severity: text_of("severity"),
            ac: text_of("ac"),
            existing: value["existing"].as_bool(),
            why: text_of("why").unwrap_or_default(),
            by: text_of("by").unwrap_or_default(),
            finding: text_of("finding").unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardCall {
    pub key: String,
    pub id: String,
    pub text: String,
}

impl CardCall {
    pub fn json(&self) -> Value {
        json!({"key": self.key, "id": self.id, "text": self.text})
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandedDone {
    pub did: String,
    pub pushed: bool,
}

impl HandedDone {
    pub fn json(&self) -> Value {
        json!({"did": self.did, "pushed": self.pushed})
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandedChange {
    pub id: String,
    pub closed: Option<String>,
    pub what: String,
    pub why: String,
    pub by: String,
    pub finding: String,
    pub at: String,
    pub open: bool,
    pub done: Option<HandedDone>,
}

impl HandedChange {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "closed": self.closed,
            "what": self.what,
            "why": self.why,
            "by": self.by,
            "finding": self.finding,
            "at": self.at,
            "open": self.open,
            "done": self.done.as_ref().map(HandedDone::json),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleKind {
    Fixed,
    Settled,
    Left,
    Call,
    Agreed,
    Debating,
}

impl SettleKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            SettleKind::Fixed => "fixed",
            SettleKind::Settled => "settled",
            SettleKind::Left => "left",
            SettleKind::Call => "call",
            SettleKind::Agreed => "agreed",
            SettleKind::Debating => "debating",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettleLine {
    pub kind: SettleKind,
    pub text: String,
    pub review: String,
    pub session: String,
}

impl SettleLine {
    pub fn json(&self) -> Value {
        let mut one = json!({"kind": self.kind.as_str(), "text": self.text});
        if self.kind == SettleKind::Call {
            one["review"] = json!(self.review);
            one["session"] = json!(self.session);
        }
        one
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettleState {
    pub findings: BTreeMap<String, SettleLine>,
    pub top: String,
}

impl SettleState {
    pub fn json(&self) -> Value {
        let lines: Map<String, Value> = self
            .findings
            .iter()
            .map(|(id, line)| (id.clone(), line.json()))
            .collect();
        json!({"findings": lines, "top": self.top})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListedFinding {
    pub id: String,
    pub title: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub area: Option<String>,
    pub problem: Option<String>,
    pub fix: Option<String>,
    pub fallback: Option<String>,
    pub stays: Option<String>,
    pub severity: Option<String>,
    pub ac: Option<String>,
    pub existing: Option<bool>,
    pub state: String,
    pub mark: String,
    pub why: String,
    pub since: Option<String>,
    pub link: Option<String>,
}

impl ListedFinding {
    pub fn is_open(&self) -> bool {
        self.state == "open" || self.state == "asked" || self.state == "agreed"
    }

    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), json!(self.id));
        map.insert("title".into(), json!(self.title));
        map.insert("file".into(), json!(self.file));
        map.insert("line".into(), json!(self.line));
        map.insert("where".into(), json!(self.area));
        map.insert("problem".into(), json!(self.problem));
        map.insert("fix".into(), json!(self.fix));
        map.insert("fallback".into(), json!(self.fallback));
        map.insert("stays".into(), json!(self.stays));
        map.insert("severity".into(), json!(self.severity));
        map.insert("ac".into(), json!(self.ac));
        map.insert("existing".into(), json!(self.existing));
        map.insert("state".into(), json!(self.state));
        map.insert("mark".into(), json!(self.mark));
        map.insert("why".into(), json!(self.why));
        if let Some(since) = &self.since {
            map.insert("since".into(), json!(since));
        }
        map.insert("link".into(), json!(self.link));
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixedFinding {
    pub id: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub area: Option<String>,
    pub problem: Option<String>,
    pub link: Option<String>,
}

impl FixedFinding {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "file": self.file,
            "line": self.line,
            "problem": self.problem,
            "link": self.link,
        })
    }
}

pub struct Item {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub word: String,
    pub detail: ItemDetail,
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
    item.kind == "finding" && item.detail.existing != Some(true)
}

fn open_change(item: &Item) -> bool {
    item.kind == "change" && item.state == "open"
}

fn line(item: &Item) -> Option<SettleLine> {
    let said = |otherwise: &str| {
        if item.said.is_empty() {
            otherwise.to_string()
        } else {
            item.said.clone()
        }
    };
    let (kind, text) = match (mark_of(&item.state), item.state.as_str()) {
        ("done" | "fixed locally", _) => (
            SettleKind::Fixed,
            "fixed, checked by the review".to_string(),
        ),
        ("not relevant", _) => (SettleKind::Settled, "agreed: not a problem".to_string()),
        ("left as is", _) => (
            SettleKind::Left,
            format!("left as is: {}", said("what stays open was not said")),
        ),
        (_, "your_call") => (
            SettleKind::Call,
            format!("your call · {}", said("no agreement")),
        ),
        (_, "agreed") => (SettleKind::Agreed, "your session builds it".to_string()),
        (_, "debating") => (SettleKind::Debating, "debating".to_string()),
        _ => return None,
    };
    Some(SettleLine {
        kind,
        text,
        review: String::new(),
        session: String::new(),
    })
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
                    .map(|text| ItemDetail::from_json(&text))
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

    pub fn calls(&self, since: i64) -> Vec<CardCall> {
        self.findings()
            .filter(|item| item.state == "your_call")
            .map(|item| {
                let why = if item.said.is_empty() {
                    "no agreement"
                } else {
                    &item.said
                };
                CardCall {
                    key: format!("call:{}:{since}", item.id),
                    id: item.id.clone(),
                    text: format!("{}: {why}", item.id),
                }
            })
            .collect()
    }

    pub fn changes_alone(&self) -> u32 {
        let rides = |change: &Item| {
            self.findings().any(|finding| {
                change.detail.finding == finding.id && mark_of(&finding.state).is_empty()
            })
        };
        let alone = self.iter().filter(|item| open_change(item) && !rides(item));
        u32::try_from(alone.count()).unwrap_or(u32::MAX)
    }

    pub fn handed(&self) -> Vec<HandedChange> {
        self.iter()
            .filter(|item| item.kind == "change")
            .map(|item| {
                let pushed =
                    ["pushed", "done"].contains(&item.state.as_str()) && !item.said.is_empty();
                let over = matches!(item.state.as_str(), "left_as_is" | "not_relevant");
                let open = open_change(item);
                let did = if item.said.is_empty() {
                    "no note".to_string()
                } else {
                    item.said.clone()
                };
                let done = (!open && !over).then_some(HandedDone { did, pushed });
                let closed = match (item.closed.is_empty(), over) {
                    (false, _) => Some(item.closed.clone()),
                    (true, true) => Some(mark_of(&item.state).to_string()),
                    (true, false) => None,
                };
                HandedChange {
                    id: item.id.clone(),
                    closed,
                    what: item.what.clone(),
                    why: item.detail.why.clone(),
                    by: item.detail.by.clone(),
                    finding: item.detail.finding.clone(),
                    at: item.found.clone(),
                    open,
                    done,
                }
            })
            .collect()
    }

    pub fn settle(&self, pic: &prw_pr::picture::Picture) -> SettleState {
        let findings: BTreeMap<String, SettleLine> = self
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
        SettleState { findings, top }
    }

    pub fn listed(&self) -> Vec<ListedFinding> {
        self.findings()
            .map(|item| ListedFinding {
                id: item.id.clone(),
                title: item.detail.title.clone(),
                file: item.detail.file.clone(),
                line: item.detail.line,
                area: item.detail.area.clone(),
                problem: item.detail.problem.clone(),
                fix: item.detail.fix.clone(),
                fallback: item.detail.fallback.clone(),
                stays: item.detail.stays.clone(),
                severity: item.detail.severity.clone(),
                ac: item.detail.ac.clone(),
                existing: item.detail.existing,
                state: item.state.clone(),
                mark: mark_of(&item.state).to_string(),
                why: item.said.clone(),
                since: None,
                link: None,
            })
            .collect()
    }

    pub fn fixed(&self) -> Vec<FixedFinding> {
        self.findings()
            .filter(|item| ["done", "fixed locally"].contains(&mark_of(&item.state)))
            .map(|item| FixedFinding {
                id: item.id.clone(),
                file: item.detail.file.clone(),
                line: item.detail.line,
                area: item.detail.area.clone(),
                problem: item.detail.problem.clone(),
                link: None,
            })
            .collect()
    }

    pub fn comments(&self) -> usize {
        self.iter().filter(|item| item.kind == "comment").count()
    }
}

#[cfg(test)]
#[path = "tests/items.rs"]
mod tests;
