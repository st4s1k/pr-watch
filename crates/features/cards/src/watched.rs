//! The watched repos, for the native window's Repos list: each repo of the status with its Auto review switch, and why it
//! could not be read, or that its first read is still to come. A repo added a moment ago is in the list at once.
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};

/// The watched repos of the status.
pub struct Watched;

impl Watched {
    /// `[{name, repo, autoReview, waiting, error}]`, in the order of the config; `error` is empty when the repo reads well.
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
