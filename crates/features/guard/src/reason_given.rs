use prw_core::session::{Kind, Tool};
use serde_json::Value;

use crate::limits::Limits;
use crate::Error;

pub(crate) struct ReasonGiven<'a> {
    call: &'a Value,
    limits: &'a Limits,
}

impl<'a> ReasonGiven<'a> {
    pub(crate) fn of(call: &'a Value, limits: &'a Limits) -> Self {
        Self { call, limits }
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        if !self.limits.cli.provider().info().guard_requires_why()
            || self.limits.kind != Kind::Review
        {
            return Ok(());
        }
        if self.call["tool_name"].as_str() != Some("Bash") {
            return Ok(());
        }
        if self
            .call
            .get("agent_id")
            .is_some_and(|id| !id.is_null() && id.as_str() != Some(""))
        {
            return Ok(());
        }
        let command = self.call["tool_input"]["command"]
            .as_str()
            .unwrap_or_default();
        if Self::exempt(command) {
            return Ok(());
        }
        let description = self.call["tool_input"]["description"]
            .as_str()
            .unwrap_or_default();
        if Self::has_reason(description) {
            return Ok(());
        }
        Err(Error::NoWhy)
    }

    fn exempt(command: &str) -> bool {
        let Some(first) = command.split_whitespace().next() else {
            return false;
        };
        let first = first.trim_matches(['\'', '"']);
        first == "rm" || Tool::is_own_program(first)
    }

    fn has_reason(description: &str) -> bool {
        let words: Vec<&str> = description.split_whitespace().collect();
        words.iter().enumerate().any(|(i, word)| {
            i >= 1
                && matches!(*word, "—" | "–" | "-" | "--")
                && i + 2 < words.len()
                && words[i + 1].eq_ignore_ascii_case("to")
        })
    }
}
