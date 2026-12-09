use super::{Check, FileChange, Remark, Summary, Verdict};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    pub summary: Summary,
    pub title: String,
    pub head: String,
    pub files: Vec<FileChange>,
    pub comments: Vec<Remark>,
    pub reviews: Vec<Verdict>,
    pub checks: Vec<Check>,
}
