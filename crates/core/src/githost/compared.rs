use prw_types::commitsha::CommitSha;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub behind: u32,
    pub base: CommitSha,
}
