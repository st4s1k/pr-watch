use prw_core::jira::adf;
use prw_jira::{Given, Section, NOT_YET};
use serde_json::Value;

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QaSeen {
    Written,
    Empty,
}

pub struct WordsOwed<'a> {
    pub key: &'a str,
    pub finishes: bool,
    pub last_merge: bool,
    pub qa: Option<QaSeen>,
    pub given: &'a Given,
}

impl WordsOwed<'_> {
    pub fn qa_empty(nodes: &[Value]) -> bool {
        let section = Section { name: "For QA" };
        section.bounds(nodes).is_some_and(|bounds| {
            let first = nodes[bounds]
                .iter()
                .map(adf::plain)
                .find(|line| !line.trim().is_empty());
            first.is_none_or(|line| line.trim().eq_ignore_ascii_case(NOT_YET))
        })
    }

    pub fn at_done(&self) -> Result<(), Error> {
        let key = self.key;
        match self.given {
            Given::Missing
                if self.finishes && self.last_merge && self.qa == Some(QaSeen::Empty) =>
            {
                Err(Error::Refused(format!(
                    "{key}: the story's For QA is not written. Give it: `step {key} done --words <file>` (the QA note), or `--words none`"
                )))
            }
            Given::Said(_) if !self.last_merge => Err(Error::Refused(format!(
                "{key}: the story's For QA is not yours, because another subtask of it is still open: say `step {key} done`"
            ))),
            Given::Missing | Given::Nothing | Given::Said(_) => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/wordsowed.rs"]
mod tests;
