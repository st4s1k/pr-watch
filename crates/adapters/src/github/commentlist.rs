use prw_core::githost::HostComment;

use super::fields::Fields;

pub(super) struct CommentList;

impl CommentList {
    pub(super) fn read(text: &str) -> Result<Vec<HostComment>, serde_json::Error> {
        Fields::list(text)?
            .iter()
            .map(|one| Self::comment(&Fields(one)))
            .collect()
    }

    fn comment(one: &Fields<'_>) -> Result<HostComment, serde_json::Error> {
        Ok(HostComment {
            id: one.id()?,
            by: one.login_of("user"),
            body: one.text("body"),
        })
    }
}

#[cfg(test)]
#[path = "tests/commentlist.rs"]
mod tests;
