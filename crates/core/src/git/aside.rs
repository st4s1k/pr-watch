use prw_types::commitsha::CommitSha;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Aside(CommitSha);

impl Aside {
    pub fn new(sha: CommitSha) -> Self {
        Self(sha)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
