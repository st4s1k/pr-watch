#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostReview {
    pub id: u64,
    pub by: Option<String>,
    pub state: String,
    pub commit: String,
    pub submitted: String,
    pub body: String,
}
