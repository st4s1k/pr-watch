use prw_types::gitlogin::GitLogin;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitAuthor {
    pub login: Option<GitLogin>,
    pub email: String,
}
