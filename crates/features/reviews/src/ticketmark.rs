use prw_pr::engine::PrivateHead;
use prw_store::decision::Change;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

const CHANGED: &str = "ticket-changed";
const EDITED_AT: &str = "ticket-edited-at";
const DECIDED_AT: &str = "ticket-decided-at";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Edited,
    Decided,
}

impl Why {
    fn head_note(self) -> &'static str {
        match self {
            Why::Edited => EDITED_AT,
            Why::Decided => DECIDED_AT,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketMark {
    pub said: String,
    pub head: Option<String>,
    pub why: Why,
}

impl TicketMark {
    pub fn of(conn: &Db, key: &str) -> Result<Option<Self>, Failure> {
        let notes = keep::Keep::on(conn);
        let Some(said) = notes.note_get(CHANGED, key)? else {
            return Ok(None);
        };
        let decided = notes.note_get(DECIDED_AT, key)?;
        let (why, head) = match decided {
            Some(head) => (Why::Decided, Some(head)),
            None => (Why::Edited, notes.note_get(EDITED_AT, key)?),
        };
        Ok(Some(Self { said, head, why }))
    }

    pub fn stands(conn: &Db, key: &str) -> Result<bool, Failure> {
        Ok(Self::of(conn, key)?.is_some())
    }

    pub fn put(key: &str, said: &str, why: Why, reviewed: &str) -> Vec<Change> {
        let note = |kind, value: &str| Change::NoteText {
            kind,
            key: key.into(),
            value: value.into(),
        };
        let mut changes = vec![note(CHANGED, said), note(why.head_note(), reviewed)];
        changes.extend(PrivateHead::clears(key));
        changes
    }

    pub fn forget(conn: &Db, key: &str) -> Result<(), Failure> {
        for kind in [CHANGED, EDITED_AT, DECIDED_AT] {
            keep::Keep::on(conn).note_del(kind, key)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ticketmark.rs"]
mod tests;
