use std::collections::HashMap;

use prw_core::log::OrLog;
use prw_core::started::Started;
use prw_store::keep::Keep;
use prw_store::store::Db;
use serde::{Deserialize, Serialize};

use crate::keptlines::KIND;
use crate::rules::storyfacts::StoryFacts;
use crate::storydue::Due;

const REFUSED: &str = " refused";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Refusal {
    version: Option<String>,
    updated: String,
    facts: StoryFacts,
}

impl Refusal {
    fn of(due: &Due) -> Self {
        Self {
            version: Started::version().map(str::to_string),
            updated: due.updated.clone(),
            facts: due.facts.clone(),
        }
    }
}

#[derive(Default)]
pub(crate) struct RefusedWords(HashMap<String, Refusal>);

impl RefusedWords {
    pub(crate) fn take_in(&mut self, key: &str, text: &str) {
        if let Some(story) = key.strip_suffix(REFUSED) {
            if let Ok(refusal) = serde_json::from_str(text) {
                self.0.insert(story.to_string(), refusal);
            }
        }
    }

    pub(crate) fn hold(&self, due: &Due) -> bool {
        self.0
            .get(&due.story)
            .is_some_and(|one| *one == Refusal::of(due))
    }

    pub(crate) fn put(&mut self, conn: &Db, due: &Due) {
        let refusal = Refusal::of(due);
        if let Ok(text) = serde_json::to_string(&refusal) {
            Keep::on(conn)
                .note_put(KIND, &format!("{}{REFUSED}", due.story), &text)
                .or_log("refused words note");
        }
        self.0.insert(due.story.clone(), refusal);
    }

    pub(crate) fn forget(&mut self, conn: &Db, story: &str) {
        if self.0.remove(story).is_some() {
            Keep::on(conn)
                .note_del(KIND, &format!("{story}{REFUSED}"))
                .or_log("refused words note");
        }
    }

    pub(crate) fn forget_all(&mut self, conn: &Db) {
        for story in self.stories() {
            self.forget(conn, &story);
        }
    }

    pub(crate) fn stories(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}
