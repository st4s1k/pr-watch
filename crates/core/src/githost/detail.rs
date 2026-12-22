use super::{Check, FileChange, Remark, Summary, Verdict};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    pub summary: Summary,
    pub title: String,
    pub head: String,
    pub head_oid: String,
    pub draft: bool,
    pub merged_at: Option<String>,
    pub url: String,
    pub merge_state: String,
    pub files: Vec<FileChange>,
    pub files_counted: u64,
    pub comments: Vec<Remark>,
    pub reviews: Vec<Verdict>,
    pub checks: Vec<Check>,
}
