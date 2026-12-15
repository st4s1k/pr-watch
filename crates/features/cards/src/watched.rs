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
                    "host": text(&repo["host"]),
                    "repo": text(&repo["repo"]),
                    "branch": text(&repo["branch"]),
                    "autoReview": truthy(&repo["autoReview"]),
                    "waiting": truthy(&repo["waiting"]),
                    "error": text(&repo["error"]),
                    "mainCi": repo["mainCi"],
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/watched.rs"]
mod tests;
