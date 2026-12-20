use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::myprs::Piece;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarkChoice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

impl MarkChoice {
    pub fn read_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Self>, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::Null => Ok(Vec::new()),
            Value::String(raw) => {
                if raw.trim().is_empty() {
                    Ok(Vec::new())
                } else {
                    serde_json::from_str(&raw).map_err(serde::de::Error::custom)
                }
            }
            Value::Array(_) => serde_json::from_value(value).map_err(serde::de::Error::custom),
            Value::Bool(_) | Value::Number(_) | Value::Object(_) => {
                Err(serde::de::Error::custom("expected string or array"))
            }
        }
    }

    pub fn write_list<S: Serializer>(choices: &[Self], serializer: S) -> Result<S::Ok, S::Error> {
        let value = serde_json::to_value(choices).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&value.to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldMark {
    #[serde(
        deserialize_with = "MarkChoice::read_list",
        serialize_with = "MarkChoice::write_list"
    )]
    pub choices: Vec<MarkChoice>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FoldStep {
    On,
    Running,
    Button,
    #[default]
    #[serde(other)]
    Nothing,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldPlace {
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldFix {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fallback: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stays: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplyWait {
    #[serde(deserialize_with = "NullDefault::read")]
    pub since: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ReplyPart {
    Text {
        #[serde(default, deserialize_with = "NullDefault::read")]
        pieces: Vec<Piece>,
    },
    List {
        #[serde(default)]
        start: Option<i64>,
        #[serde(default, deserialize_with = "NullDefault::read")]
        items: Vec<Vec<Piece>>,
    },
    Code {
        #[serde(default, deserialize_with = "NullDefault::read")]
        text: String,
    },
    Diff {
        #[serde(default, deserialize_with = "NullDefault::read")]
        line: String,
        #[serde(default, deserialize_with = "NullDefault::read")]
        text: String,
        #[serde(default, deserialize_with = "NullDefault::read")]
        key: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplyLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub parts: Vec<ReplyPart>,
}

impl ReplyLine {
    pub fn read_vec<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Self>, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::Array(items) => {
                serde_json::from_value(Value::Array(items)).map_err(serde::de::Error::custom)
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_) => Ok(Vec::new()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplyThread {
    #[serde(deserialize_with = "ReplyLine::read_vec")]
    pub older: Vec<ReplyLine>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub earlier: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub newest: Vec<ReplyLine>,
    pub wait: Option<ReplyWait>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldReplies {
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
    pub thread: Option<ReplyThread>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FindingOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub problem: String,
    pub thread: Option<ReplyThread>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: FoldPlace,
    #[serde(deserialize_with = "NullDefault::read")]
    pub send: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<FoldMark>,
    pub fix: Option<FoldFix>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettledFindingOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub problem: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub how: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fixed: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: FoldPlace,
    pub replies: Option<FoldReplies>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<FoldMark>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommentSaid {
    #[serde(deserialize_with = "NullDefault::read")]
    pub look: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommentState {
    #[serde(deserialize_with = "NullDefault::read")]
    pub outdated: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub answered: String,
    pub said: Option<CommentSaid>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftPost {
    #[serde(deserialize_with = "NullDefault::read")]
    pub thread: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommentDraft {
    #[serde(deserialize_with = "NullDefault::read")]
    pub head: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub post: Option<DraftPost>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommentOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    pub first: Option<ReplyLine>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: CommentState,
    pub thread: Option<ReplyThread>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: FoldPlace,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<FoldMark>,
    pub draft: Option<CommentDraft>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EndedSession {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ended_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum EndedPart {
    Session(EndedSession),
    Comment(Box<CommentOpens>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckRerun {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: FoldStep,
    #[serde(deserialize_with = "NullDefault::read")]
    pub started: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckRan {
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckTold {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub required: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rerun: CheckRerun,
    pub ran: Option<CheckRan>,
    pub told: Option<CheckTold>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehindStale {
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehindSolve {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: FoldStep,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehindNow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: FoldStep,
    #[serde(deserialize_with = "NullDefault::read")]
    pub disabled: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehindNote {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub detail: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BehindOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub quiet: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    pub stale: Option<BehindStale>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tail: String,
    pub solve: Option<BehindSolve>,
    pub now: Option<BehindNow>,
    pub note: Option<BehindNote>,
    pub commits: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaitAfter {
    #[serde(deserialize_with = "NullDefault::read")]
    pub pr: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaitLink {
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoldCheck {
    pub kind: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoldPr {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub seen: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mine: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoldCondition {
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub check: Option<HoldCheck>,
    pub pr: Option<HoldPr>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gone: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub names: Vec<HoldPr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marked: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaitMark {
    #[serde(deserialize_with = "NullDefault::read")]
    pub yours: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ticket: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    pub link: Option<WaitLink>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub by: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub conditions: Vec<HoldCondition>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaitOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    pub after: Option<WaitAfter>,
    pub mark: Option<WaitMark>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandedFile {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandedCommand {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandedWhy {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandedDone {
    #[serde(deserialize_with = "NullDefault::read")]
    pub did: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pushed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChangeOpens {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark_done: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub files: Vec<HandedFile>,
    pub command: Option<HandedCommand>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub by: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    pub why: Option<HandedWhy>,
    pub done: Option<HandedDone>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergeLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FoldOpens {
    #[serde(rename = "finding")]
    Finding(Box<FindingOpens>),
    #[serde(rename = "settledfinding")]
    SettledFinding(Box<SettledFindingOpens>),
    #[serde(rename = "comment")]
    Comment(Box<CommentOpens>),
    #[serde(rename = "ended")]
    Ended {
        #[serde(default, deserialize_with = "NullDefault::read")]
        parts: Vec<EndedPart>,
    },
    #[serde(rename = "check")]
    Check(Box<CheckOpens>),
    #[serde(rename = "conflict")]
    Conflict(Box<BehindOpens>),
    #[serde(rename = "behind")]
    Behind(Box<BehindOpens>),
    #[serde(rename = "wait")]
    Wait(Box<WaitOpens>),
    #[serde(rename = "change")]
    Change(Box<ChangeOpens>),
    #[serde(rename = "merge")]
    Merge {
        #[serde(default)]
        line: Option<MergeLine>,
    },
    #[serde(rename = "sessioncall")]
    SessionCall {
        #[serde(default, deserialize_with = "NullDefault::read")]
        text: String,
    },
}

impl FoldOpens {
    pub fn from_json(value: Value) -> Option<Self> {
        serde_json::from_value(value).ok()
    }
}

#[cfg(test)]
#[path = "tests/foldopens.rs"]
mod tests;
