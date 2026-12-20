use crate::sessions::{ScreenRun, ScreenSize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TerminalError(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalFolder {
    pub label: String,
    pub path: PathBuf,
    pub repo: Option<String>,
    pub pr: Option<prw_types::PrNumber>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TermCursor {
    pub row: usize,
    pub col: u16,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TermPos {
    pub row: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermRange {
    pub from: TermPos,
    pub to: TermPos,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalSnapshot {
    pub rows: Vec<Vec<ScreenRun>>,
    pub cursor: TermCursor,
    pub size: ScreenSize,
    pub version: u64,
    pub bracketed_paste: bool,
    pub exited: Option<u32>,
}
