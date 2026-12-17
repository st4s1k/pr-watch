use prw_core::jira::adf;
use prw_types::settings::Repo;
use prw_types::PrNumber;
use serde_json::Value;

use crate::section::Section;

const HEADING: &str = "Pull requests";

pub struct PullTable;

pub fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl PullTable {
    pub fn find(nodes: &[Value]) -> Option<usize> {
        let bounds = Section { name: HEADING }.bounds(nodes)?;
        let start = bounds.start;
        nodes[bounds]
            .iter()
            .position(|node| node["type"] == "table")
            .map(|next| start + next)
    }

    pub fn names(row: &Value, pr: &str, pull: Option<(&str, PrNumber)>) -> bool {
        let pr = squeezed(pr);
        let text = squeezed(&adf::plain(row));
        let written = text.match_indices(&pr).any(|(at, _)| {
            !text[at + pr.len()..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
        });
        written
            || pull.is_some_and(|(repo, number)| {
                adf::links(row)
                    .into_iter()
                    .filter_map(Repo::pull_of)
                    .any(|(linked, at)| {
                        at == number && linked.repo.as_str().eq_ignore_ascii_case(repo)
                    })
            })
    }
}
