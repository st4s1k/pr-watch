use crate::read::{self, Read};
use crate::remind::Remind;
use crate::rules::newcomments::{CommentLine, CommentTriage, TriageDue};
use crate::testing::Testing;
use crate::Error;
use prw_core::events;
use prw_core::log::OrLog;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, StateDef, TableDef, Who};
use prw_store::chat::Chat;
use prw_store::door::{self, Advance, Machine};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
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
        NewComment::New => StateDef::waits(
            "new",
            "New comment",
            Mover::You {
                press: "see or reply",
                limit: Limit::Remind,
            },
        ),
        NewComment::Seen => StateDef::over("seen", "Seen"),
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
pub(crate) const PENDING_TRIAGE: &str = "ticket-comment-pending";
pub(crate) const TRIAGED: &str = "ticket-comment-triage";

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

    pub fn pending_triage_id(conn: &Db, key: &str) -> Option<String> {
        Self::note(conn, PENDING_TRIAGE, key)
            .and_then(|value| value["id"].as_str().map(String::from))
            .filter(|id| !id.is_empty())
    }

    pub(crate) fn set_pending_triage(conn: &Db, key: &str, comment_id: &str) {
        if !comment_id.is_empty() {
            Self::put(conn, PENDING_TRIAGE, key, &json!({"id": comment_id}));
        }
    }

    pub(crate) fn clear_pending_triage(conn: &Db, key: &str) {
        keep::Keep::on(conn)
            .note_del(PENDING_TRIAGE, key)
            .or_log("clear pending triage");
    }

    pub fn triaged_id(conn: &Db, key: &str) -> Option<String> {
        Self::note(conn, TRIAGED, key)
            .and_then(|value| value["id"].as_str().map(String::from))
            .filter(|id| !id.is_empty())
    }

    pub fn mark_triaged(conn: &Db, key: &str, comment_id: &str) {
        let current =
            Self::note(conn, KEPT, key).and_then(|kept| kept["id"].as_str().map(String::from));
        let already_current = current
            .as_deref()
            .is_some_and(|id| Self::triaged_id(conn, key).as_deref() == Some(id));
        if !already_current || current.as_deref() == Some(comment_id) {
            Self::put(conn, TRIAGED, key, &json!({"id": comment_id}));
        }
        if Self::pending_triage_id(conn, key).as_deref() == Some(comment_id) {
            Self::clear_pending_triage(conn, key);
        }
    }

    pub fn put_bubble(
        conn: &mut Db,
        chat_id: &str,
        triage: &CommentTriage,
        now: i64,
    ) -> Result<i64, prw_store::ChatError> {
        if !triage.comment_id.is_empty() {
            if let Some(n) = Chat::messages(conn, chat_id, 0)
                .into_iter()
                .find(|one| one["fields"]["comment"].as_str() == Some(triage.comment_id.as_str()))
                .and_then(|one| one["n"].as_i64())
            {
                return Ok(n);
            }
        }
        let fields = json!({"from": "Jira", "comment": triage.comment_id});
        Chat::add(
            conn,
            chat_id,
            "session",
            "say",
            &triage.bubble(now),
            &fields,
            now,
        )
    }

    pub fn due_triages(conn: &Db, state_dir: &StateDir) -> Vec<CommentTriage> {
        let kept = Read::kept(conn);
        let testing = Testing::given(state_dir);
        let mut out = Vec::new();
        for row in kept["rows"].as_array().into_iter().flatten() {
            if row["mine"] != true {
                continue;
            }
            let Some(key) = row["key"].as_str() else {
                continue;
            };
            let status = row["status"].as_str().unwrap_or("");
            let category = row["category"].as_str().unwrap_or("");
            let machine = Self::of(conn, key);
            let comment = Self::note(conn, KEPT, key);
            let pending = Self::pending_triage_id(conn, key);
            let triaged = Self::triaged_id(conn, key);
            let due = TriageDue {
                key,
                category,
                status,
                in_testing: testing.named(status),
                held: read::held_in_jira(row),
                state: machine.state(),
                comment: comment.as_ref(),
                pending_id: pending.as_deref(),
                triaged_id: triaged.as_deref(),
            };
            if let Some(triage) = due.decide() {
                out.push(triage);
            }
        }
        out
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
        Some(CommentLine::of(
            &comment,
            &Remind::said(conn, Self::TABLE, key, kept.since),
        ))
    }
}

#[cfg(test)]
#[path = "tests/newcomment.rs"]
mod tests;
