use prw_core::githost::{Post, Posted};
use serde_json::Value;

use super::fields::Fields;

pub(super) struct PostedAnswer;

impl PostedAnswer {
    pub(super) fn read(text: &str) -> Result<Posted, serde_json::Error> {
        let answer: Value = serde_json::from_str(text)?;
        let pr = Fields(&answer)
            .get("data")
            .get("repository")
            .get("pullRequest");
        Ok(Posted {
            reviews: pr.get("reviews").each("nodes", Self::post),
            comments: pr.get("comments").each("nodes", Self::post),
        })
    }

    fn post(one: &Fields<'_>) -> Post {
        Post {
            node: one.text("id"),
            id: one.0["databaseId"].as_u64(),
            by: one.login_of("author"),
            state: one.text("state"),
            hidden: one.0["isMinimized"] == true,
            body: one.text("body"),
        }
    }
}

#[cfg(test)]
#[path = "tests/postedanswer.rs"]
mod tests;
