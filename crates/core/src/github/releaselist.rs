pub(super) struct ReleaseList;

impl ReleaseList {
    pub(super) fn path(repo: &str) -> String {
        format!("repos/{repo}/releases?per_page=30")
    }
}
