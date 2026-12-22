use prw_types::commitsha::CommitSha;
use prw_types::optid::OptionId;
use prw_types::PrNumber;
use serde::{Deserialize, Serialize};

use crate::handsteps::HandSteps;
use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Which {
    Prs,
    Mine,
}

impl Which {
    pub fn key(self) -> &'static str {
        match self {
            Which::Prs => "prs",
            Which::Mine => "mine",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sure {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub yes: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Can {
    Offer,
    Used,
    #[default]
    #[serde(other)]
    No,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Delete {
    #[serde(rename = "state", deserialize_with = "NullDefault::read")]
    pub can: Can,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    pub ask: Option<Sure>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Deployed {
    Yes,
    No,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeployChip {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: Deployed,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
}

impl DeployChip {
    pub fn mark(&self) -> &'static str {
        match self.state {
            Deployed::Yes => "\u{2713}",
            Deployed::No => "\u{b7}",
            Deployed::Unknown => "?",
        }
    }

    pub fn words(&self) -> String {
        format!(" \u{b7} {} {}", self.name, self.mark())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BranchState {
    #[default]
    There,
    Deleted,
    Fork,
    Used(Vec<PrNumber>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedCommit {
    pub sha: CommitSha,
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaterCommits {
    pub commits: Vec<MergedCommit>,
    pub more: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Author {
    pub login: String,
    pub name: String,
    pub you: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merger {
    pub login: String,
    pub you: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedFacts {
    pub repo: String,
    pub number: PrNumber,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub branch_tip: Option<CommitSha>,
    pub author: Author,
    pub merged_by: Option<Merger>,
    pub merged_at: i64,
    pub state: BranchState,
    pub later: LaterCommits,
    pub deploys: Vec<DeployChip>,
    pub hand: Option<HandSteps>,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedSource {
    pub prs: Vec<MergedFacts>,
    pub mine: Vec<MergedFacts>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub number: PrNumber,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub branch: String,
    #[serde(rename = "branchTip", with = "OptionId")]
    pub branch_tip: Option<CommitSha>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub meta: String,
    pub by: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub deploys: Vec<DeployChip>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gone: bool,
    pub refused: Option<String>,
    pub delete: Option<Delete>,
    pub hand: Option<HandSteps>,
}

impl MergedRow {
    pub fn pr(&self) -> MergedPr {
        MergedPr {
            repo: self.repo.clone(),
            pr: self.number,
        }
    }

    pub fn merged_branch(&self) -> MergedBranch {
        MergedBranch {
            pr: self.pr(),
            tip: self.branch_tip.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedPr {
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pr: PrNumber,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedBranch {
    #[serde(flatten)]
    pub pr: MergedPr,
    #[serde(with = "OptionId")]
    pub tip: Option<CommitSha>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bulk {
    #[serde(flatten)]
    pub sure: Sure,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: Vec<MergedBranch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedList {
    #[serde(deserialize_with = "NullDefault::read")]
    pub heading: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<MergedRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub older: Vec<MergedRow>,
    #[serde(rename = "olderWord")]
    pub older_word: Option<String>,
    pub bulk: Option<Bulk>,
}

impl MergedList {
    pub fn all(&self) -> impl Iterator<Item = &MergedRow> {
        self.rows.iter().chain(self.older.iter())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedAnswer {
    pub prs: Option<MergedList>,
    pub mine: Option<MergedList>,
}

impl MergedAnswer {
    pub fn list(&self, which: Which) -> Option<&MergedList> {
        match which {
            Which::Prs => self.prs.as_ref(),
            Which::Mine => self.mine.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergedPress {
    Remove(MergedPr),
    Branch(MergedBranch),
    Clear(Vec<MergedPr>),
    Branches(Vec<MergedBranch>),
    Hand(MergedPr, String, bool),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergedBranchResult {
    #[serde(flatten)]
    pub pr: MergedPr,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedPressed {
    pub message: String,
    pub refused: Vec<MergedBranchResult>,
}

impl MergedPressed {
    pub fn in_full(message: String) -> Self {
        Self {
            message,
            refused: Vec::new(),
        }
    }
}
