use prw_core::githost::LineComment;

use super::fields::Fields;

pub(super) struct LineList;

impl LineList {
    pub(super) fn read(text: &str) -> Result<Vec<LineComment>, serde_json::Error> {
        Ok(Fields::list(text)?
            .iter()
            .map(|one| Self::line(&Fields(one)))
            .collect())
    }

    fn line(one: &Fields<'_>) -> LineComment {
        LineComment {
            id: one.u64("id"),
            review: one.u64("pull_request_review_id"),
            path: one.text("path"),
            line: one.number("line"),
            by: one.login(),
            body: one.text("body"),
        }
    }
}

#[cfg(test)]
#[path = "tests/linelist.rs"]
mod tests;
