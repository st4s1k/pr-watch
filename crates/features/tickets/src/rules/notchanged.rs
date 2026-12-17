use prw_jira::Section;
use serde_json::Value;

use super::line::Line;
use super::storyfacts::StoryFacts;

const HEADING: &str = "Not changed";

pub struct NotChanged<'a> {
    pub facts: &'a StoryFacts,
    pub before: Option<&'a StoryFacts>,
}

impl NotChanged<'_> {
    fn leaves(&self, line: &Line) -> bool {
        let keys = line.keys();
        let lead = line.lead_key();
        let done = keys
            .iter()
            .filter(|key| Some(**key) != lead)
            .any(|key| self.facts.became_over(self.before, key));
        let open = keys
            .iter()
            .any(|key| self.facts.part(key).is_some_and(|part| !part.over));
        done && !open
    }

    pub fn draw(&self, nodes: &mut Vec<Value>) {
        if self.before.is_none() {
            return;
        }
        let Some(bounds) = (Section { name: HEADING }).bounds(nodes) else {
            return;
        };
        let gone = Section::places(nodes, bounds.clone(), |node| self.leaves(&Line::of(node)));
        if !gone.is_empty() {
            *nodes = Section::without(std::mem::take(nodes), &gone, bounds);
        }
    }
}
