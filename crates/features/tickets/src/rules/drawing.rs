use serde_json::Value;

use super::known::Known;
use super::notchanged::NotChanged;
use super::pullrows::PullRows;
use super::storyfacts::StoryFacts;
use super::waits::Waits;

pub struct Drawing<'a> {
    pub facts: &'a StoryFacts,
    pub before: Option<&'a StoryFacts>,
    pub known: &'a Known,
    pub make: bool,
}

impl Drawing<'_> {
    pub fn of(&self, nodes: &[Value]) -> Option<Vec<Value>> {
        let mut drawn = nodes.to_vec();
        PullRows {
            facts: self.facts,
            make: self.make,
        }
        .draw(&mut drawn);
        Waits {
            facts: self.facts,
            before: self.before,
            known: self.known,
            make: self.make,
        }
        .draw(&mut drawn);
        NotChanged {
            facts: self.facts,
            before: self.before,
        }
        .draw(&mut drawn);
        (drawn != nodes).then_some(drawn)
    }
}

#[cfg(test)]
#[path = "tests/drawing.rs"]
mod tests;
