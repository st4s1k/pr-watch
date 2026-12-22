use prw_core::log::OrLog;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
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

#[cfg(test)]
thread_local! {
    static NOTE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_note_reads() {
    NOTE_READS.set(0);
}

#[cfg(test)]
pub(crate) fn note_reads() -> usize {
    NOTE_READS.get()
}

#[cfg(test)]
fn count_read() {
    NOTE_READS.set(NOTE_READS.get() + 1);
}

impl KeptLines {
    pub(crate) fn read(conn: &Db, story: &str) -> Result<Option<KeptLines>, Failure> {
        #[cfg(test)]
        count_read();
        let text = keep::Keep::on(conn).note_get(KIND, story)?;
        Ok(text.as_deref().and_then(Self::parse))
    }

    pub(crate) fn notes(conn: &Db) -> Result<Vec<(String, String)>, Failure> {
        #[cfg(test)]
        count_read();
        keep::Keep::on(conn).notes(KIND)
    }

    pub(crate) fn parse(text: &str) -> Option<KeptLines> {
        serde_json::from_str(text).ok()
    }

    pub(crate) fn put(&self, conn: &Db, story: &str) {
        if let Ok(text) = serde_json::to_string(self) {
            keep::Keep::on(conn)
                .note_put(KIND, story, &text)
                .or_log("story lines note");
        }
    }

    pub(crate) fn mark_qa_written(conn: &Db, story: &str, kept: Option<&mut KeptLines>) {
        let Some(note) = kept.filter(|one| one.qa_empty) else {
            return;
        };
        note.qa_empty = false;
        note.put(conn, story);
    }
}
