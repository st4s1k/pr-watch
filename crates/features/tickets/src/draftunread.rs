use prw_types::failure::{refused, Failure};

#[derive(Debug, thiserror::Error)]
pub enum DraftUnread {
    #[error("the draft is not JSON: {0}")]
    NotJson(#[source] serde_json::Error),
    #[error("the draft's lost press cannot be read: {0}")]
    LostPress(#[source] serde_json::Error),
    #[error("the titles kept from lost presses cannot be read: {0}")]
    LostTitles(#[source] serde_json::Error),
}

impl From<DraftUnread> for Failure {
    fn from(why: DraftUnread) -> Self {
        refused(why)
    }
}
