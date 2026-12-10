use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use serde_json::Value;

use super::fields::Fields;

macro_rules! state {
    () => {
        "state mergeCommit { oid }"
    };
}

macro_rules! requested {
    () => {
        "reviewRequests(first: 100) { nodes { requestedReviewer { ... on User { login } } } }"
    };
}

macro_rules! summary {
    () => {
        concat!("state author { login } baseRefName body ", requested!())
    };
}

pub(super) struct ViewAnswer;

impl ViewAnswer {
    pub(super) const STATE: &str = state!();

    pub(super) const REQUESTS: &str = concat!(state!(), " ", requested!());

    pub(super) const SUMMARY: &str = summary!();

    pub(super) const DETAIL: &str = concat!(
        summary!(),
        " title headRefName ",
        "files(first: 100) { nodes { path additions deletions } } ",
        "comments(last: 100) { nodes { author { login } body } } ",
        "reviews(last: 100) { nodes { author { login } state body } } ",
        "commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { nodes { ",
        "... on CheckRun { name conclusion } ... on StatusContext { name: context state } } } } } } }"
    );

    pub(super) fn summary(view: &Value) -> Summary {
        Self::brief(&Fields(view))
    }

    pub(super) fn detail(view: &Value) -> Detail {
        let rollup = &view["commits"]["nodes"][0]["commit"]["statusCheckRollup"];
        let view = Fields(view);
        Detail {
            summary: Self::brief(&view),
            title: view.text("title"),
            head: view.text("headRefName"),
            files: view.get("files").each("nodes", |file| FileChange {
                path: file.text("path"),
                added: file.number("additions"),
                removed: file.number("deletions"),
            }),
            comments: view.get("comments").each("nodes", |one| Remark {
                by: one.login(),
                body: one.text("body"),
            }),
            reviews: view.get("reviews").each("nodes", |one| Verdict {
                by: one.login(),
                state: one.text("state"),
                body: one.text("body"),
            }),
            checks: Fields(rollup).get("contexts").each("nodes", |one| Check {
                name: one.text("name"),
                conclusion: one
                    .some_text("conclusion")
                    .unwrap_or_else(|| one.text("state")),
            }),
        }
    }

    fn brief(view: &Fields<'_>) -> Summary {
        Summary {
            state: view.text("state"),
            author: view.login(),
            base: view.text("baseRefName"),
            body: view.text("body"),
            requested: view
                .get("reviewRequests")
                .each("nodes", |one| {
                    one.get("requestedReviewer").some_text("login")
                })
                .into_iter()
                .flatten()
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "tests/viewanswer.rs"]
mod tests;
