use std::fmt;

use crate::reach::Reach;
use crate::ticketboard::capability::Capability;

pub mod adf;
pub mod confluence;
pub mod metadata;
pub mod ticket;
mod worklog;

pub use worklog::{WorklogEntry, Wrote};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    NoSite(String),
    NoLogin(String),
    Refused(String),
    Network { reach: Reach, line: String },
    Failed { status: Option<u16>, line: String },
    Unsupported(Capability),
}

impl fmt::Display for Fail {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::NoSite(line)
            | Fail::NoLogin(line)
            | Fail::Refused(line)
            | Fail::Network { line, .. }
            | Fail::Failed { line, .. } => out.write_str(line),
            Fail::Unsupported(what) => write!(out, "The ticket board cannot {what}."),
        }
    }
}

impl Fail {
    pub fn about(&self, field: &str) -> bool {
        let Fail::Failed { line, .. } = self else {
            return false;
        };
        let prefix = format!("{field}: ");
        line.split_once(": ").is_some_and(|(_, found)| {
            let mut found = found.split("; ").peekable();
            found.peek().is_some() && found.all(|one| one.starts_with(&prefix))
        })
    }

    pub fn status(&self) -> Option<u16> {
        match self {
            Fail::Refused(_) => Some(401),
            Fail::Failed { status, .. } => *status,
            Fail::NoSite(_) | Fail::NoLogin(_) | Fail::Network { .. } | Fail::Unsupported(_) => {
                None
            }
        }
    }

    pub fn refuses_the_words(&self) -> bool {
        matches!(
            self,
            Fail::Failed {
                status: Some(400 | 413 | 422),
                ..
            }
        )
    }

    pub fn is_network(&self) -> bool {
        matches!(self, Fail::Network { .. })
    }

    pub fn reach(&self) -> Reach {
        match self {
            Fail::Network { reach, .. } => *reach,
            Fail::Refused(_)
            | Fail::Failed {
                status: Some(401 | 429 | 500..=599),
                ..
            } => Reach::Turned,
            Fail::NoSite(_) | Fail::NoLogin(_) | Fail::Failed { .. } | Fail::Unsupported(_) => {
                Reach::Answered
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/jira.rs"]
mod tests;
