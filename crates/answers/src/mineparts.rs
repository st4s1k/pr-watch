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
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoReviewLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockedLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub lead: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rest: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hover: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastRead {
    #[serde(deserialize_with = "NullDefault::read")]
    pub age: String,
    #[serde(deserialize_with = "NullDefault::read")]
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
    #[serde(deserialize_with = "NullDefault::read")]
    pub red_since: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    #[serde(deserialize_with = "NullDefault::read")]
    pub login: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub approved: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TakenOff {
    #[serde(deserialize_with = "NullDefault::read")]
    pub login: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub group: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupChoice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub new: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reviewers {
    #[serde(deserialize_with = "NullDefault::read")]
    pub people: Vec<Person>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub asked_line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub off: Vec<TakenOff>,
    pub default: Option<Offer>,
    #[serde(deserialize_with = "NullDefault::read")]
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
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub b: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFact {
    #[serde(deserialize_with = "NullDefault::read")]
    pub pieces: Vec<ReviewFactPiece>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FactLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub mode: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub facts: Vec<ReviewFact>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFacts {
    #[serde(deserialize_with = "NullDefault::read")]
    pub mac: FactLine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedHead {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub dir: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedItem {
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedFile {
    #[serde(deserialize_with = "NullDefault::read")]
    pub head: FixedHead,
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<FixedItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFixed {
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub files: Vec<FixedFile>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettledSection {
    #[serde(deserialize_with = "NullDefault::read")]
    pub heading: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldPress {
    #[serde(rename = "do", deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<PressAsk>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PressAsk {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldOwner {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<String>,
    pub again: Option<FoldPress>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub start: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub holds: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: RowMark,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub call: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub body: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub part: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub owner: FoldOwner,
    #[serde(default)]
    pub opens: Option<FoldOpens>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FoldLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    pub left: Option<u64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub checks: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(deserialize_with = "NullDefault::read")]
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
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<FoldRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardFold {
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: FoldLine,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<FoldRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub green: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub heads: Vec<String>,
    pub soft: Option<SoftFold>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewSettled {
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sections: Vec<SettledSection>,
}
