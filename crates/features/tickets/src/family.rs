//! A story and its subtasks: what one session says across them. One session works them one after another and asks
//! under the key of the ticket it is on, so the story's row and card show the questions open among all of them, each
//! under its key, and the line of where the subtasks' PRs stand (`pr_line`).
use std::collections::HashMap;

use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::prs::Pr;
use crate::question::Question;
use crate::ticket::Ticket;

/// A ticket and its subtasks' keys (none for a ticket with no subtask).
#[derive(Clone, Copy)]
pub struct Family<'a> {
    key: &'a str,
    subtasks: &'a [String],
}

/// {story: its subtasks' keys}, for each story that has any, in the read's order.
pub fn all(rows: &[&Value]) -> HashMap<String, Vec<String>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        if let (Some(parent), Some(key)) = (row["parent"]["key"].as_str(), row["key"].as_str()) {
            found.entry(parent.into()).or_default().push(key.into());
        }
    }
    found
}

/// The steps a story's PR line may stand in for: its session is not before the PR (or has none).
fn shows_prs(state: &str) -> bool {
    matches!(state, "" | "pr" | "finishing" | "moving_jira")
}

impl<'a> Family<'a> {
    pub fn new(key: &'a str, subtasks: &'a [String]) -> Family<'a> {
        Family { key, subtasks }
    }

    pub fn key(&self) -> &'a str {
        self.key
    }

    pub fn subtasks(&self) -> &'a [String] {
        self.subtasks
    }

    /// The keys whose questions a card lists: the ticket's own, then its subtasks'.
    pub fn keys(&self) -> Vec<String> {
        std::iter::once(self.key.to_string())
            .chain(self.subtasks.iter().cloned())
            .collect()
    }

    /// (key, question) of each question open among `keys()`, in their order.
    fn asking(&self, conn: &Connection) -> Vec<(String, String)> {
        self.keys()
            .into_iter()
            .filter_map(|key| Question::asked(conn, &key).map(|text| (key, text)))
            .collect()
    }

    /// The story's stage line: its own kept step `base` with the open questions of its family added (`asks` the first,
    /// `told` all, each with its key), and `stand` (where the subtasks' PRs are, `pr_line`) in the words' place while
    /// the story's own step is none or at its PR. A story whose family says nothing keeps `base` as it is.
    pub fn stage(
        &self,
        conn: &Connection,
        base: Option<Value>,
        stand: Option<String>,
    ) -> Option<Value> {
        if self.subtasks.is_empty() {
            return base;
        }
        let asked = self.asking(conn);
        let state = base.as_ref().and_then(|one| one["state"].as_str());
        let stand = stand.filter(|_| shows_prs(state.unwrap_or("")));
        if asked.is_empty() && stand.is_none() {
            return base;
        }
        let mut line =
            base.unwrap_or_else(|| json!({"state": "", "word": "", "text": "", "reminded": null}));
        if let Some((_, first)) = asked.first().filter(|_| line["asks"].is_null()) {
            line["asks"] = json!(first);
        }
        if !asked.is_empty() {
            line["told"] = json!(asked
                .iter()
                .map(|(key, question)| json!({"key": key, "question": question}))
                .collect::<Vec<_>>());
        }
        if let Some(text) = stand {
            line["text"] = json!(text);
        }
        Some(line)
    }

    /// The story's PR line from its subtasks' PRs, none while they have none: "PRs open · 2 of 5 merged · #109 in review", or
    /// "3 PRs merged" once none is open. A story has no PR of its own. The word after the counts is the first open PR's
    /// state.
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
        let word = first.word(conn);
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

    /// True when the ticket or one of its subtasks has a step kept: its row has the Steps link.
    pub fn has_steps(&self, conn: &Connection) -> bool {
        self.keys()
            .iter()
            .any(|one| Ticket::of(conn, one).step_word().is_some())
    }
}
