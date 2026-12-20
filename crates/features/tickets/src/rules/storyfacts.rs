use serde::{Deserialize, Serialize};

use super::part::Part;
use super::pull::Pull;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryFacts {
    pub key: String,
    pub url: String,
    pub title: String,
    pub parts: Vec<Part>,
    pub pulls: Vec<Pull>,
}

impl StoryFacts {
    pub fn lone(&self) -> bool {
        self.parts.len() == 1 && self.parts[0].key == self.key
    }

    pub fn all_over(&self) -> bool {
        !self.parts.is_empty() && self.parts.iter().all(|part| part.over)
    }

    pub fn part(&self, key: &str) -> Option<&Part> {
        self.parts.iter().find(|part| part.key == key)
    }

    pub fn became_over(&self, before: Option<&StoryFacts>, key: &str) -> bool {
        self.part(key).is_some_and(|part| part.over)
            && before
                .and_then(|before| before.part(key))
                .is_some_and(|part| !part.over)
    }

    pub fn pull_called(&self, name: &str, number: u64) -> Option<usize> {
        self.pulls.iter().position(|pull| pull.is(name, number))
    }
}
