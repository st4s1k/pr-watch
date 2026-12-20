use std::collections::{HashMap, HashSet};

use prw_store::claimed::story_in;
use serde_json::Value;

use crate::points;
use crate::read;

#[derive(Default)]
struct Family<'a> {
    own: Option<&'a Value>,
    subtasks: Vec<&'a Value>,
}

pub(crate) struct StoryRows<'a> {
    pub data: &'a Value,
    pub all: Vec<&'a Value>,
    pub foreign: HashSet<String>,
    families: HashMap<&'a str, Family<'a>>,
}

impl<'a> StoryRows<'a> {
    pub(crate) fn new(data: &'a Value) -> Self {
        Self {
            data,
            all: read::all(data),
            foreign: HashSet::new(),
            families: HashMap::new(),
        }
    }

    pub(crate) fn of(data: &'a Value) -> Self {
        Self::new(data).indexed()
    }

    pub(crate) fn indexed(mut self) -> Self {
        let mut families: HashMap<&str, Family> = HashMap::new();
        for &row in &self.all {
            if let Some(key) = row["key"].as_str() {
                families.entry(key).or_default().own.get_or_insert(row);
            }
            if let Some(story) = story_in(row) {
                families.entry(story).or_default().subtasks.push(row);
            }
        }
        for family in families.values_mut() {
            family
                .subtasks
                .sort_by_key(|row| row["key"].as_str().unwrap_or_default());
        }
        self.foreign = points::foreign_of(&self.all);
        self.families = families;
        self
    }

    pub(crate) fn own(&self, story: &str) -> Option<&'a Value> {
        self.families.get(story).and_then(|family| family.own)
    }

    pub(crate) fn subtasks(&self, story: &str) -> &[&'a Value] {
        self.families
            .get(story)
            .map_or(&[], |family| family.subtasks.as_slice())
    }
}
