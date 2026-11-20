//! A new Jira comment by someone else on a ticket of yours, done ones too: the ticket's row turns amber with the
//! comment's link until you answer on Jira, press the link or open the ticket's Chat. The check reads a ticket's
//! comments only when its `updated` moved since the last check (one read of Jira's search already holds it). The first
//! sight of a ticket only keeps its print: nothing before it counts. PR Watch's own comments and yours never count. It
//! reminds once after `tickets.remind_hours`, as any state you owe. Nothing here starts a session or a reply.
use crate::remind::Remind;
use crate::Error;
use prw_core::door::{self, Advance, Machine};
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::store::Connection;
use prw_core::table::{Limit, Owner, Registry, StateDef, TableDef, Who};
use prw_core::{events, keep};
use serde_json::{json, Value};

states!(NewComment { New, Seen });

events!(
    /// A ticket's new comment: every word the `comment` table holds as an event.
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

/// The note of a ticket's print: `{"updated", "since"}`, Jira's `updated` of the last read and the second after which a
/// comment is new.
pub(crate) const PRINT: &str = "ticket-comment-print";
/// The note of the newest comment of someone else not yet seen: `{"id", "who", "url", "at", "asks", "text"}`.
pub(crate) const KEPT: &str = "ticket-comment";

impl NewComment {
    pub(crate) fn of(conn: &Connection, key: &str) -> Machine<NewComment> {
        Machine::of(key, door::Kept::read(conn, Self::TABLE, key).ok().flatten())
    }

    pub(crate) fn note(conn: &Connection, kind: &str, key: &str) -> Option<Value> {
        let text = keep::Keep::on(conn).note_get(kind, key).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    pub(crate) fn put(conn: &Connection, kind: &str, key: &str, value: &Value) {
        let _ = keep::Keep::on(conn).note_put(kind, key, &value.to_string());
    }

    /// One move of the ticket's comment through the door.
    pub(crate) fn send(
        advance: Advance<'_, NewComment>,
        reg: &Registry,
        conn: &mut Connection,
        now: i64,
    ) -> Result<(), Error> {
        advance
            .why("a comment on its ticket")
            .send(conn, reg, now)
            .map(|_| ())
            .map_err(Error::from)
    }

    /// The row's line when a comment is new: {"kind", "tone", "text", "href", "reminded"}.
    pub fn line(conn: &Connection, key: &str) -> Option<Value> {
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
