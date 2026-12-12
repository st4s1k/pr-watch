use std::collections::HashMap;

use prw_store::store::Db;
use serde_json::{json, Value};

use crate::prs::Pr;
use crate::question::Question;
use crate::ticket::Ticket;

#[derive(Clone, Copy)]
pub struct Family<'a> {
    key: &'a str,
    subtasks: &'a [String],
}

pub fn all(rows: &[&Value]) -> HashMap<String, Vec<String>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        if let (Some(parent), Some(key)) = (row["parent"]["key"].as_str(), row["key"].as_str()) {
            found.entry(parent.into()).or_default().push(key.into());
        }
    }
    found
}

fn shows_prs(state: &str) -> bool {
    matches!(
        state,
        "" | "pr" | "finishing" | "local" | "moving_jira" | "your_call"
    )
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

    pub fn keys(&self) -> Vec<String> {
        std::iter::once(self.key.to_string())
            .chain(self.subtasks.iter().cloned())
            .collect()
    }

    fn asking(&self, conn: &Db) -> Vec<(String, String)> {
        self.keys()
            .into_iter()
            .filter_map(|key| Question::asked(conn, &key).map(|text| (key, text)))
            .collect()
    }

    pub fn stage(&self, conn: &Db, base: Option<Value>, stand: Option<String>) -> Option<Value> {
        if self.subtasks.is_empty() {
            return base;
        }
        let asked = self.asking(conn);
        let waiting = base
            .as_ref()
            .and_then(|one| one["href"].as_str())
            .is_some_and(|href| !href.is_empty());
        let state = base.as_ref().and_then(|one| one["state"].as_str());
        let stand = stand.filter(|_| !waiting && shows_prs(state.unwrap_or("")));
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
            line["yours"] = json!(false);
        }
        Some(line)
    }

    pub fn pr_line(&self, conn: &Db, prs: &HashMap<String, Vec<Pr>>) -> Option<String> {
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

    pub fn has_steps(&self, conn: &Db) -> bool {
        self.keys()
            .iter()
            .any(|one| Ticket::of(conn, one).step_word().is_some())
    }
}
