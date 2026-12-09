use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use serde_json::Value;

use super::fields::Fields;

pub(super) struct ViewAnswer;

impl ViewAnswer {
    pub(super) const SUMMARY: &str = "state,author,baseRefName,body,reviewRequests";
    pub(super) const DETAIL: &str =
        "title,state,author,headRefName,baseRefName,body,files,comments,reviews,statusCheckRollup";

    pub(super) fn summary(text: &str) -> Result<Summary, serde_json::Error> {
        let view: Value = serde_json::from_str(text)?;
        Ok(Self::brief(&Fields(&view)))
    }

    pub(super) fn detail(text: &str) -> Result<Detail, serde_json::Error> {
        let view: Value = serde_json::from_str(text)?;
        let view = Fields(&view);
        Ok(Detail {
            summary: Self::brief(&view),
            title: view.text("title"),
            head: view.text("headRefName"),
            files: view.each("files", |file| FileChange {
                path: file.text("path"),
                added: file.number("additions"),
                removed: file.number("deletions"),
            }),
            comments: view.each("comments", |one| Remark {
                by: one.login(),
                body: one.text("body"),
            }),
            reviews: view.each("reviews", |one| Verdict {
                by: one.login(),
                state: one.text("state"),
                body: one.text("body"),
            }),
            checks: view.each("statusCheckRollup", |one| Check {
                name: one.text("name"),
                conclusion: one.text("conclusion"),
            }),
        })
    }

    fn brief(view: &Fields<'_>) -> Summary {
        Summary {
            state: view.text("state"),
            author: view.login(),
            base: view.text("baseRefName"),
            body: view.text("body"),
            requested: view
                .each("reviewRequests", |one| one.some_text("login"))
                .into_iter()
                .flatten()
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "tests/viewanswer.rs"]
mod tests;
