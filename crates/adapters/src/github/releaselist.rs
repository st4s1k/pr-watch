use prw_types::reposlug::RepoSlug;

pub(super) struct ReleaseList;

impl ReleaseList {
    pub(super) fn path(repo: &RepoSlug) -> String {
        format!("repos/{repo}/releases?per_page=30")
    }
}
