//! The question a session asks you on a ticket: asked, then answered by you, or taken back by the session.
use crate::Error;
use prw_core::door::{self, Machine};
use prw_core::events;
use prw_core::state::{link, table_of, Event, Link, State};
use prw_core::states;
use prw_core::store::Connection;
use prw_core::table::{Limit, Owner, Registry, StateDef, TableDef, Who};
use prw_core::{clock, keep};
use prw_pr::engine::QUESTIONS;
use serde_json::{json, Value};

states!(Question { Asked, Answered });

events!(
    /// A question's messages: every word the `question` table holds as an event.
    QuestionEvent {
        Ask = "ask",
        Answer = "answer",
    }
);

fn def(state: Question) -> StateDef {
    match state {
        Question::Asked => StateDef {
            id: "asked",
            word: "Asked",
            owner: Owner::You,
            limit: Some(Limit::Remind),
            end: false,
        },
        Question::Answered => StateDef {
            id: "answered",
            word: "Answered",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::ANY_SESSION];

impl State for Question {
    type Event = QuestionEvent;
    const TABLE: &'static str = "question";
    const ALL: &'static [Question] = Question::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Question>] {
        match self {
            Question::Asked => {
                const {
                    &[link(
                        QuestionEvent::Answer,
                        Question::Answered,
                        YOU_OR_SESSION,
                    )]
                }
            }
            // the session asks again on the same ticket
            Question::Answered => const { &[link(QuestionEvent::Ask, Question::Asked, SESSION)] },
        }
    }

    fn first() -> &'static [Link<Question>] {
        const { &[link(QuestionEvent::Ask, Question::Asked, SESSION)] }
    }
}

impl Question {
    /// The note holding the text of the question a ticket's session has open.
    pub(crate) const ASKED: &'static str = "ticket-ask";
    /// The session's reply to your answer, kept while the question it opened again is open.
    pub(crate) const REPLY: &'static str = "ticket-reply";

    /// The question of the ticket `key`, as the door keeps it.
    pub fn of(conn: &Connection, key: &str) -> Machine<Question> {
        Machine::of(key, door::Kept::read(conn, Self::TABLE, key).ok().flatten())
    }
}

impl Question {
    /// True right after your answer: the newest move of the question is the answer you gave, and no step of the ticket
    /// came since. A new ask, an unask (the session's own answer) or a step ends it.
    pub fn answered_last(conn: &Connection, key: &str) -> bool {
        let Ok(Some(asked)) = door::MoveRow::last(conn, Self::TABLE, key) else {
            return false;
        };
        if asked.event != QuestionEvent::Answer.word() || asked.by != "you" {
            return false;
        }
        let stepped = door::MoveRow::last(conn, crate::flow::TABLE, key)
            .ok()
            .flatten();
        stepped.is_none_or(|step| step.id < asked.id)
    }

    /// The session's reply to your answer, while the question it opened again is open.
    pub fn replied(conn: &Connection, key: &str) -> Option<String> {
        Self::asked(conn, key)?;
        keep::Keep::on(conn)
            .note_get(Self::REPLY, key)
            .ok()
            .flatten()
    }

    /// The question a ticket's session has open, if one is.
    pub fn asked(conn: &Connection, key: &str) -> Option<String> {
        let open = Self::of(conn, key).state() == Some(Question::Asked);
        open.then(|| {
            keep::Keep::on(conn)
                .note_get(Self::ASKED, key)
                .ok()
                .flatten()
        })
        .flatten()
    }

    /// Your answer arrived: the question is answered, as you.
    pub fn answered(
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        now: i64,
    ) -> Result<(), Error> {
        Self::advance(reg, conn, key, QuestionEvent::Answer, Who::You, now)?;
        keep::Keep::on(conn).note_del(Self::REPLY, key)?;
        crate::answer::Answer::clear_unsent(conn, key)
    }

    /// One move of the ticket's question through the door.
    pub fn advance(
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        event: QuestionEvent,
        who: Who,
        now: i64,
    ) -> Result<(), Error> {
        Self::of(conn, key)
            .advance(event, who)
            .why("its session asks")
            .send(conn, reg, now)
            .map(|_| ())
            .map_err(Error::from)
    }

    /// The questions for someone else of `key`, each {id, for, blocks, parts, pr, asked, decided}.
    pub fn all(conn: &Connection, key: &str) -> Vec<Value> {
        keep::Keep::on(conn)
            .note_get(QUESTIONS, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
            .unwrap_or_default()
    }

    /// Keep the questions of `key` as given.
    pub fn keep_all(conn: &mut Connection, key: &str, all: &[Value]) -> Result<(), Error> {
        keep::Keep::on(conn)
            .note_put(QUESTIONS, key, &Value::Array(all.to_vec()).to_string())
            .map_err(Error::from)
    }

    /// What a question stops, as the person wrote it: "" for nothing ("none", "nothing" or no words).
    pub(crate) fn blocks_text(blocks: &str) -> &str {
        let text = blocks.trim();
        if matches!(text.to_lowercase().as_str(), "" | "none" | "nothing") {
            ""
        } else {
            text
        }
    }

    /// What the kept question `one` stops: "" when it stops nothing and is built as the ticket says.
    pub(crate) fn blocks_of(one: &Value) -> &str {
        Self::blocks_text(one["blocks"].as_str().unwrap_or(""))
    }

    /// Keep a question for `role` on `key`, its id returned. `pr`: the PR it is about; `decision`: the decision of
    /// the story a private review found the architecture against (its answer settles that one).
    pub(crate) fn add(
        conn: &mut Connection,
        key: &str,
        new: &NewQuestion,
        now: i64,
    ) -> Result<String, Error> {
        let NewQuestion {
            role,
            blocks,
            parts,
            pr,
            decision,
        } = *new;
        let mut all = Self::all(conn, key);
        let id = format!("q{}", all.len() + 1);
        let mut one = json!({"id": id, "for": role, "blocks": Self::blocks_text(blocks), "parts": parts, "pr": pr,
            "asked": clock::stamp(now), "decided": null});
        if let Some(decision) = decision {
            one["decision"] = json!(decision);
        }
        all.push(one);
        Self::keep_all(conn, key, &all)?;
        Ok(id)
    }
}

/// A question to keep: for `role`, what it blocks, its `parts`, and the PR and decision it is about.
pub(crate) struct NewQuestion<'a> {
    pub role: &'a str,
    pub blocks: &'a str,
    pub parts: &'a Value,
    pub pr: Option<&'a str>,
    pub decision: Option<&'a str>,
}

pub fn table() -> TableDef {
    table_of::<Question>()
}

#[cfg(test)]
#[path = "tests/question.rs"]
mod tests;
