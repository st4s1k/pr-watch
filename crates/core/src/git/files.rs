#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    Unmerged,
    Unsaved,
    Staged,
    Replayed,
    Changed,
    Deleted,
    Tracked,
}
