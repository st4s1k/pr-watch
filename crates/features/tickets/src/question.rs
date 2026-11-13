//! The question a session asks you on a ticket: asked, then answered by you, or taken back by the session.
use prw_core::door::{self, Machine};
use prw_core::events;
use prw_core::state::{link, table_of, Event, Link, State};
use prw_core::states;
use prw_core::store::Connection;
use prw_core::table::{Owner, StateDef, TableDef, Who};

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
            limit: None,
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
    /// The question of the ticket `key`, as the door keeps it.
    pub fn of(conn: &Connection, key: &str) -> Machine<Question> {
        Machine::of(key, door::read(conn, Self::TABLE, key).ok().flatten())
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
        crate::words::asked(conn, key)?;
        crate::words::note(conn, crate::words::REPLY, key)
    }
}

pub fn table() -> TableDef {
    table_of::<Question>()
}

#[cfg(test)]
#[path = "tests/question.rs"]
mod tests;
