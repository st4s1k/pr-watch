use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};

pub struct Watched;

impl Watched {
    pub fn of(answer: &Value) -> Value {
        list(&answer["repos"])
            .iter()
            .map(|repo| {
                json!({
                    "name": text(&repo["name"]),
                    "repo": text(&repo["repo"]),
                    "autoReview": truthy(&repo["autoReview"]),
                    "waiting": truthy(&repo["waiting"]),
                    "error": text(&repo["error"]),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/watched.rs"]
mod tests;
