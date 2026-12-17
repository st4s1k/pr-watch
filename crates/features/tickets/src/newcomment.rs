use crate::remind::Remind;
use crate::Error;
use prw_core::events;
use prw_core::log::OrLog;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Owner, StateDef, TableDef, Who};
use prw_store::door::{self, Advance, Machine};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::{json, Value};

states!(NewComment { New, Seen });

events!(
    CommentEvent {
        Comment = "comment",
        See = "see",
        Answer = "answer",
    }
);

fn def(state: NewComment) -> StateDef {
    match state {
        NewComment::New => StateDef {
            id: "new",
            word: "New comment",
            owner: Owner::You,
            limit: Some(Limit::Remind),
            end: false,
        },
        NewComment::Seen => StateDef {
            id: "seen",
            word: "Seen",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
    }
}

const CHECK: &[Who] = &[Who::Check];
const YOU: &[Who] = &[Who::You];

impl State for NewComment {
    type Event = CommentEvent;
    const TABLE: &'static str = "comment";
    const ALL: &'static [NewComment] = NewComment::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<NewComment>] {
        match self {
            NewComment::New => {
                const {
                    &[
                        link(CommentEvent::See, NewComment::Seen, YOU),
                        link(CommentEvent::Answer, NewComment::Seen, CHECK),
                    ]
                }
            }
            NewComment::Seen => const { &[link(CommentEvent::Comment, NewComment::New, CHECK)] },
        }
    }

    fn first() -> &'static [Link<NewComment>] {
        const { &[link(CommentEvent::Comment, NewComment::New, CHECK)] }
    }
}

pub fn table() -> TableDef {
    table_of::<NewComment>()
}

pub(crate) const PRINT: &str = "ticket-comment-print";
pub(crate) const KEPT: &str = "ticket-comment";

impl NewComment {
    pub(crate) fn of(conn: &Db, key: &str) -> Machine<NewComment> {
        Machine::of(key, door::Kept::read(conn, Self::TABLE, key).ok().flatten())
    }

    pub(crate) fn note(conn: &Db, kind: &str, key: &str) -> Option<Value> {
        let text = keep::Keep::on(conn).note_get(kind, key).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    pub(crate) fn put(conn: &Db, kind: &str, key: &str, value: &Value) {
        keep::Keep::on(conn)
            .note_put(kind, key, &value.to_string())
            .or_log("new comment note");
    }

    pub(crate) fn send(
        advance: Advance<'_, NewComment>,
        reg: &Registry,
        conn: &mut Db,
        now: i64,
    ) -> Result<(), Error> {
        advance
            .why("a comment on its ticket")
            .send(conn, reg, now)
            .map(|_| ())
            .map_err(Error::from)
    }

    pub fn line(conn: &Db, key: &str) -> Option<Value> {
        let machine = Self::of(conn, key);
        let kept = machine
            .row()
            .filter(|_| machine.state() == Some(NewComment::New))?;
        let comment = Self::note(conn, KEPT, key)?;
        let who = comment["who"].as_str().unwrap_or("Someone");
        let words = if comment["asks"] == true {
            "asks you"
        } else {
            "commented"
        };
        Some(
            json!({"kind": "comment", "tone": "you", "text": format!("{who} {words}"),
            "href": comment["url"], "reminded": Remind::said(conn, Self::TABLE, key, kept.since)}),
        )
    }
}

#[cfg(test)]
#[path = "tests/newcomment.rs"]
mod tests;
