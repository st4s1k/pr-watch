//! What one repo's read could not do (the pattern: `crates/features/firstrun/src/error.rs`).

/// A repo's read that failed; the words are what the check reports and the failing-read note keeps.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading {repo} took over {limit}: stopped, tried again at the next check")]
    TimedOut { repo: String, limit: String },
    #[error("reading {repo} failed: {why}")]
    Failed { repo: String, why: String },
    #[error("reading {repo} gave no JSON: {why}")]
    NoJson {
        repo: String,
        #[source]
        why: serde_json::Error,
    },
    #[error("a read panicked")]
    Panicked,
}
