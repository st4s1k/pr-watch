//! Where a story's PRs stand, for its row: "PRs open · 2 of 5 merged · #109 in review"; "3 PRs merged" once none is
//! open. A story has no PR of its own: these are its subtasks' PRs, the open and the merged ones the check kept.
use std::collections::HashMap;

use prw_core::store::Connection;

use crate::family::Family;
use crate::prs::Pr;
use crate::stage;

impl Family<'_> {
    /// The story's PR line from its subtasks' PRs, none while they have none. The word after the counts is the first
    /// open PR's state.
    pub fn pr_line(&self, conn: &Connection, prs: &HashMap<String, Vec<Pr>>) -> Option<String> {
        let all: Vec<&Pr> = self
            .subtasks()
            .iter()
            .filter_map(|key| prs.get(key))
            .flatten()
            .collect();
        let merged = all.iter().filter(|pr| pr.merged).count();
        let open: Vec<&&Pr> = all.iter().filter(|pr| pr.open()).collect();
        let Some(first) = open.first() else {
            return match merged {
                0 => None,
                1 => Some("1 PR merged".into()),
                many => Some(format!("{many} PRs merged")),
            };
        };
        let word = stage::pr_word(conn, first);
        let waits = if word.is_empty() {
            format!("#{}", first.number)
        } else {
            format!("#{} {word}", first.number)
        };
        Some(format!(
            "PRs open · {merged} of {} merged · {waits}",
            merged + open.len()
        ))
    }
}
