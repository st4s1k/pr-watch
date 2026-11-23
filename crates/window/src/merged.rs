// The Merged lists' data: the wire types of `GET /api/merged` (the merged PRs of others, `prs`, and yours, `mine`, as `prw`
// words them: each line's meta, what its branch allows, the question Delete branch asks and the plan of Delete merged
// branches…) and the presses of the page's own (`POST /api/merged/remove`, `/branch`, `/clear` and `/branches`). The window
// works nothing out: it draws the lines and sends the presses.
use crate::myprs::null_default;
use serde::Deserialize;

/// Which list: others' merged PRs close PR reviews, yours close My PRs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Which {
    Prs,
    Mine,
}

impl Which {
    /// The name `prw` and the kept folds know it by.
    pub fn key(self) -> &'static str {
        match self {
            Which::Prs => "prs",
            Which::Mine => "mine",
        }
    }
}

/// A question Delete branch or Delete merged branches… asks: its title, what it says (a line each) and the red button's words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Sure {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub yes: String,
}

/// What a line's Delete branch can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Can {
    /// A click asks first.
    Offer,
    /// An open PR is on the branch: the button is there and cannot work.
    Used,
    #[default]
    #[serde(other)]
    No,
}

/// A line's Delete branch: its words, its hover and, when it can work, its question.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Delete {
    #[serde(rename = "state", deserialize_with = "null_default")]
    pub can: Can,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    pub ask: Option<Sure>,
}

/// One merged PR.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MergedRow {
    /// `repo#number`.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: u32,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// Its address on GitHub.
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
    /// "#75 · sam · 14:41".
    #[serde(deserialize_with = "null_default")]
    pub meta: String,
    /// "merged by sam", the hover of the meta.
    pub by: Option<String>,
    /// The branch is gone on GitHub.
    #[serde(deserialize_with = "null_default")]
    pub gone: bool,
    /// "feature/x not deleted: Protected branch": a branch `prw` could not delete.
    pub refused: Option<String>,
    pub delete: Option<Delete>,
}

impl MergedRow {
    /// The PR as the presses name it.
    pub fn pr(&self) -> MergedPr {
        MergedPr {
            repo: self.repo.clone(),
            pr: self.number,
        }
    }
}

/// A PR a press names: its repo and number.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MergedPr {
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub pr: u32,
}

/// Delete merged branches…: the question, and the PRs whose branches it deletes (one for each branch).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Bulk {
    #[serde(flatten)]
    pub sure: Sure,
    #[serde(deserialize_with = "null_default")]
    pub prs: Vec<MergedPr>,
}

/// One list: the lines of today (or all, when none merged today), the older ones that fold, and Delete merged branches….
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MergedList {
    /// "Merged today", or "Merged" when none merged today.
    #[serde(deserialize_with = "null_default")]
    pub heading: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<MergedRow>,
    #[serde(deserialize_with = "null_default")]
    pub older: Vec<MergedRow>,
    /// "2 more from yesterday": the fold's words; none when nothing folds.
    #[serde(rename = "olderWord")]
    pub older_word: Option<String>,
    pub bulk: Option<Bulk>,
}

impl MergedList {
    /// Every line, the shown ones and the folded ones.
    pub fn all(&self) -> impl Iterator<Item = &MergedRow> {
        self.rows.iter().chain(self.older.iter())
    }
}

/// The whole `GET /api/merged` answer: a list is left out when nothing merged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MergedAnswer {
    pub prs: Option<MergedList>,
    pub mine: Option<MergedList>,
}

impl MergedAnswer {
    pub fn parse(body: &str) -> Result<MergedAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn list(&self, which: Which) -> Option<&MergedList> {
        match which {
            Which::Prs => self.prs.as_ref(),
            Which::Mine => self.mine.as_ref(),
        }
    }
}

/// A press of the page's own on the Merged lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergedPress {
    /// ×: takes one line off the list; nothing changes on GitHub.
    Remove(MergedPr),
    /// Delete branch, after its question: deletes the PR's head branch on GitHub.
    Branch(MergedPr),
    /// Clear all: takes every line of a list off, with one press.
    Clear(Vec<MergedPr>),
    /// Delete merged branches…, after its question: one PR for each branch.
    Branches(Vec<MergedPr>),
}
