use serde::{Deserialize, Serialize};

pub use crate::foldopens::{
    BehindNote, BehindNow, BehindOpens, BehindSolve, BehindStale, ChangeOpens, CheckOpens,
    CheckRan, CheckRerun, CheckTold, CommentDraft, CommentOpens, CommentSaid, CommentState,
    DraftPost, EndedPart, EndedSession, FindingOpens, FoldFix, FoldMark, FoldOpens, FoldPlace,
    FoldReplies, FoldStep, HandedCommand, HandedDone, HandedFile, HandedWhy, HoldCheck,
    HoldCondition, HoldPr, MarkChoice, MergeLine, ReplyLine, ReplyPart, ReplyThread, ReplyWait,
    SettledFindingOpens, WaitAfter, WaitLink, WaitMark, WaitOpens,
};
use crate::myprs::RowMark;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Watch {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoReviewLine {
    pub on: bool,
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockedLine {
    pub lead: String,
    pub key: String,
    pub url: String,
    pub rest: String,
    pub text: String,
    pub hover: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastRead {
    pub age: String,
    pub when: String,
}

impl LastRead {
    pub fn active(&self) -> bool {
        !self.age.is_empty()
    }

    pub fn long(&self) -> String {
        format!("read {} ago", self.age)
    }

    pub fn short(&self) -> String {
        format!("{} old", self.age)
    }

    pub fn tip(&self, repo: &str) -> String {
        if self.when.is_empty() {
            return String::new();
        }
        let short = repo
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("This repo");
        format!(
            "{short} was last read at {}. PR Watch reads it again at the next check.",
            self.when
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MainCiState {
    Green,
    Red,
    Running,
    None,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FailingCheck {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunningCheck {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub started: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MainCi {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: MainCiState,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sha: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub commit: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub failing: Vec<FailingCheck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub going: Vec<RunningCheck>,
    #[serde(
        deserialize_with = "NullDefault::read",
        serialize_with = "NullDefault::write_empty_as_null"
    )]
    pub red_since: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub login: String,
    pub approved: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TakenOff {
    pub login: String,
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer {
    pub group: String,
    pub count: usize,
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupChoice {
    pub name: String,
    pub count: usize,
    pub new: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reviewers {
    pub people: Vec<Person>,
    pub asked_line: String,
    pub off: Vec<TakenOff>,
    pub default: Option<Offer>,
    pub groups: Vec<GroupChoice>,
}

impl Reviewers {
    pub fn asks(&self, new: &[String]) -> String {
        let who = if new.len() > 2 {
            format!("{} people", new.len())
        } else {
            new.join(", ")
        };
        let again = new
            .iter()
            .all(|login| self.off.iter().any(|off| off.login == *login));
        format!("asks {who}{}", if again { " again" } else { "" })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFactPiece {
    pub text: String,
    pub b: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFact {
    pub pieces: Vec<ReviewFactPiece>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FactLine {
    pub mode: String,
    pub facts: Vec<ReviewFact>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFacts {
    pub mac: FactLine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedHead {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dir: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedItem {
    pub line: String,
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedFile {
    pub head: FixedHead,
    pub items: Vec<FixedItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFixed {
    pub summary: String,
    pub files: Vec<FixedFile>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettledSection {
    pub heading: String,
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldPress {
    #[serde(rename = "do")]
    pub word: String,
    pub words: String,
    pub tip: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<PressAsk>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PressAsk {
    pub title: String,
    pub sub: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldOwner {
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub again: Option<FoldPress>,
    #[serde(skip_serializing_if = "NullDefault::is_false")]
    pub start: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub holds: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldRow {
    pub id: String,
    pub kind: String,
    pub mark: RowMark,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    pub title: String,
    pub who: String,
    pub words: String,
    pub call: bool,
    pub body: bool,
    pub part: String,
    pub owner: FoldOwner,
    #[serde(default)]
    pub opens: Option<FoldOpens>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldLine {
    pub state: String,
    pub left: Option<u64>,
    pub checks: bool,
    pub say: String,
    pub asked: Vec<String>,
}

impl FoldLine {
    pub fn waiting(say: &str, checks: bool) -> &str {
        match say {
            "" if checks => "waits for checks and a teammate's approval",
            "" => "waits for a teammate's approval",
            said => said,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoftFold {
    pub summary: String,
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardFold {
    pub line: FoldLine,
    pub rows: Vec<FoldRow>,
    pub green: String,
    pub heads: Vec<String>,
    pub soft: Option<SoftFold>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewSettled {
    pub summary: String,
    pub count: usize,
    pub sections: Vec<SettledSection>,
}
