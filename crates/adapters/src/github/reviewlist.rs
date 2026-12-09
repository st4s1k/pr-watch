use prw_core::githost::HostReview;

use super::fields::Fields;

pub(super) struct ReviewList;

impl ReviewList {
    pub(super) fn read(text: &str) -> Result<Vec<HostReview>, serde_json::Error> {
        Fields::list(text)?
            .iter()
            .map(|one| Self::review(&Fields(one)))
            .collect()
    }

    fn review(one: &Fields<'_>) -> Result<HostReview, serde_json::Error> {
        Ok(HostReview {
            id: one.id()?,
            by: one.login_of("user"),
            state: one.text("state"),
            commit: one.text("commit_id"),
            submitted: one.text("submitted_at"),
            body: one.text("body"),
        })
    }
}

#[cfg(test)]
#[path = "tests/reviewlist.rs"]
mod tests;
