//! The PRs in any repo that name a ticket, from GitHub's search, for the reader's facts (real.rs). A linked ticket's PRs
//! hang under it on the Jira card (linked.rs).
use std::path::Path;

use crate::facts::GhPr;
use crate::real::Real;
use crate::words::Words;

const KEY_PRS: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 20) { nodes { ... on PullRequest { number url title state headRefName baseRefName mergedAt } } } }";

/// GitHub's search finds a key anywhere in a PR, its body too: only a PR whose title or branch names it is the
/// ticket's. None when the answer has no `data`.
pub fn key_prs_of(found: &serde_json::Value, key: &str) -> Option<Vec<GhPr>> {
    let data = found.get("data").filter(|data| !data.is_null())?;
    Some(
        data["search"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(GhPr::from_json)
            .filter(|p| {
                !p.url.is_empty() && Words::names_key(&format!("{} {}", p.title, p.head), key)
            })
            .collect(),
    )
}

impl Real {
    /// The PRs that name `key`, on the host of `repo`'s origin; none when GitHub does not answer.
    pub(crate) fn prs_naming(&self, repo: &Path, key: &str) -> Option<Vec<GhPr>> {
        let (host, _) = self.origin(repo)?;
        let args = [
            "api",
            "graphql",
            "-f",
            &format!("query={KEY_PRS}"),
            "-f",
            &format!("q=\"{key}\" type:pr"),
        ];
        let found = self.gh(&host, args.map(String::from).to_vec())?;
        key_prs_of(&found, key)
    }
}

#[cfg(test)]
#[path = "tests/keyprs.rs"]
mod tests;
