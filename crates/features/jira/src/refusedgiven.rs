use prw_core::log::OrLog;
use prw_store::keep::{clear_note, Keep};
use prw_store::store::{AsRx, Db, Tx};
use prw_types::failure::Failure;
use prw_types::TicketKey;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::refusedat::RefusedAt;
use crate::words::{Words, STORY_LINES};

const REFUSED: &str = " words-refused";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedGiven {
    #[serde(flatten)]
    pub at: RefusedAt,
    pub words: Words,
    pub why: String,
}

impl RefusedGiven {
    fn key(story: &TicketKey) -> String {
        format!("{story}{REFUSED}")
    }

    pub fn is_key(key: &str) -> bool {
        key.ends_with(REFUSED)
    }

    pub fn read(rx: &impl AsRx, story: &TicketKey) -> Result<Option<Self>, Failure> {
        let text = Keep::on(rx).note_get(STORY_LINES, &Self::key(story))?;
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub fn holds(&self, updated: &str, words: &Words) -> bool {
        self.at == RefusedAt::now(updated) && self.words == *words
    }

    pub fn put(&self, conn: &Db, story: &TicketKey) {
        Keep::on(conn)
            .note_put(STORY_LINES, &Self::key(story), &json!(self).to_string())
            .or_log("refused session words note");
    }

    pub fn forget(conn: &Db, story: &TicketKey) {
        conn.write(|tx| Self::forget_in(tx, story))
            .or_log("refused session words note");
    }

    pub(crate) fn forget_in(tx: &Tx<'_>, story: &TicketKey) -> Result<(), Failure> {
        clear_note(tx, STORY_LINES, &Self::key(story))
    }
}
