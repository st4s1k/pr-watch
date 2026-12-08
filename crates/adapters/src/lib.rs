pub mod gh;
pub mod gitcli;
pub mod github;
pub mod jira;
pub mod notify;
pub mod programs;
pub mod provider;
pub mod session;

#[cfg(test)]
#[path = "tests/error.rs"]
mod error_words;
