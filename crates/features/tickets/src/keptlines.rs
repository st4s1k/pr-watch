use prw_core::log::OrLog;
use prw_store::keep;
use prw_store::store::Db;
use serde::{Deserialize, Serialize};

use crate::rules::storyfacts::StoryFacts;

pub(crate) const KIND: &str = prw_jira::STORY_LINES;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct KeptLines {
    pub rule: u32,
    pub updated: String,
    pub named: Vec<String>,
    pub no_comment: bool,
    pub qa_empty: bool,
    pub facts: StoryFacts,
}

impl KeptLines {
    pub(crate) fn read(conn: &Db, story: &str) -> Option<KeptLines> {
        let text = keep::Keep::on(conn).note_get(KIND, story).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    pub(crate) fn mark_qa_written(conn: &Db, story: &str) {
        let Some(mut note) = Self::read(conn, story).filter(|one| one.qa_empty) else {
            return;
        };
        note.qa_empty = false;
        if let Ok(text) = serde_json::to_string(&note) {
            keep::Keep::on(conn)
                .note_put(KIND, story, &text)
                .or_log("story lines note");
        }
    }
}
