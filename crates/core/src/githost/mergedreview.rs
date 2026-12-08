use prw_types::gitlogin::GitLogin;

pub struct MergedReview {
    pub author: Option<GitLogin>,
    pub reviewers: Vec<GitLogin>,
}
