use prw_jira::{Section, NOT_YET};
use serde_json::Value;

use super::markdown::Markdown;
use super::part::Part;
use super::pullstate::PullState;
use super::storyfacts::StoryFacts;

pub struct FirstComment<'a> {
    pub facts: &'a StoryFacts,
    pub before: Option<&'a StoryFacts>,
}

impl FirstComment<'_> {
    fn ended_with_no_code(&self, part: &Part) -> bool {
        let coded = |part: &Part| {
            self.facts
                .pulls
                .iter()
                .any(|pull| pull.mine && pull.ticket == part.key)
        };
        part.mine && self.facts.became_over(self.before, &part.key) && !coded(part)
    }

    pub fn due(&self) -> bool {
        let ready = self.facts.pulls.iter().any(|pull| {
            pull.mine && matches!(pull.state, PullState::Open | PullState::Merged { .. })
        });
        ready
            || self
                .facts
                .parts
                .iter()
                .any(|part| self.ended_with_no_code(part))
    }

    pub fn nodes() -> Vec<Value> {
        vec![
            Section { name: "Status" }.heading(),
            Section { name: "For QA" }.heading(),
            Markdown::paragraph(NOT_YET),
        ]
    }
}

#[cfg(test)]
#[path = "tests/firstcomment.rs"]
mod tests;
