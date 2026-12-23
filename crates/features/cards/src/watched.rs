use prw_answers::mineparts::MainCi;
use prw_answers::myprs::Watched as WatchedRepo;
use serde_json::Value;

use crate::mineentry::{list, text, truthy};

pub struct Watched;

impl Watched {
    pub fn of(answer: &Value) -> Value {
        serde_json::to_value(Self::typed(answer)).unwrap_or_else(|_| Value::Array(Vec::new()))
    }

    pub fn typed(answer: &Value) -> Vec<WatchedRepo> {
        list(&answer["repos"])
            .iter()
            .map(|repo| {
                let main_ci = (!repo["mainCi"].is_null())
                    .then(|| serde_json::from_value::<MainCi>(repo["mainCi"].clone()).ok())
                    .flatten();
                WatchedRepo {
                    name: text(&repo["name"]).to_string(),
                    host: text(&repo["host"]).to_string(),
                    repo: text(&repo["repo"]).to_string(),
                    branch: text(&repo["branch"]).to_string(),
                    auto_review: truthy(&repo["autoReview"]),
                    waiting: truthy(&repo["waiting"]),
                    error: text(&repo["error"]).to_string(),
                    main_ci,
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/watched.rs"]
mod tests;
