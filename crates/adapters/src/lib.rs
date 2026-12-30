pub(crate) mod agyguard;
pub mod gitcli;
pub mod github;
pub mod handles;
pub(crate) mod httpbody;
pub(crate) mod httppool;
pub mod httpprobe;
pub mod jira;
pub mod keychain;
pub mod notify;
pub mod programs;
pub mod provider;
pub mod session;
pub mod slack;
pub mod systemclock;
pub(crate) mod testenv;
pub mod tokens;

#[cfg(test)]
#[path = "tests/error.rs"]
mod error_words;

#[cfg(test)]
#[path = "tests/pid.rs"]
pub(crate) mod pid;
