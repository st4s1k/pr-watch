use prw_core::githost::{Check, Detail, FileChange, Remark, Summary, Verdict};
use prw_types::PrNumber;
use serde_json::Value;

use super::fields::Fields;
use super::prquery::PrQuery;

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

    pub(super) fn detail_fields(number: PrNumber) -> String {
        let summary = Self::SUMMARY;
        let checks = PrQuery::first_checks(number);
        format!(
            "{summary} title headRefName headRefOid isDraft mergedAt url mergeStateStatus \
             files(first: 100) {{ totalCount nodes {{ path additions deletions }} }} \
             comments(last: 100) {{ nodes {{ databaseId author {{ login }} body }} }} \
             reviews(last: 100) {{ nodes {{ databaseId author {{ login }} state body }} }} \
             {checks}"
        )
    }

    pub(super) fn summary(view: &Value) -> Summary {
        Self::brief(&Fields(view))
    }

    pub(super) fn detail(view: &Value, checks: Vec<Check>) -> Detail {
        let view = Fields(view);
        Detail {
            summary: Self::brief(&view),
            title: view.text("title"),
            head: view.text("headRefName"),
            head_oid: view.text("headRefOid"),
            draft: view.flag("isDraft"),
            merged_at: view.some_text("mergedAt"),
            url: view.text("url"),
            merge_state: view.text("mergeStateStatus"),
            files: view.get("files").each("nodes", |file| FileChange {
                path: file.text("path"),
                added: file.number("additions"),
                removed: file.number("deletions"),
            }),
            files_counted: view.get("files").u64("totalCount"),
            comments: view.get("comments").each("nodes", |one| Remark {
                id: one.u64("databaseId"),
                by: one.login(),
                body: one.text("body"),
            }),
            reviews: view.get("reviews").each("nodes", |one| Verdict {
                id: one.u64("databaseId"),
                by: one.login(),
                state: one.text("state"),
                body: one.text("body"),
            }),
            checks,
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
