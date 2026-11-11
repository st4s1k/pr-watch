//! The question a session asks you on a ticket: asked, then answered by you, or taken back by the session.
use prw_core::states;
use prw_core::table::{build, First, Move, Owner, StateDef, TableDef, Who};

states!(Question { Asked, Answered });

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

const FIRST: [First<Question>; 1] = [("ask", Question::Asked, SESSION)];

const MOVES: [Move<Question>; 2] = [
    (
        Question::Asked,
        "answer",
        Question::Answered,
        YOU_OR_SESSION,
    ),
    (Question::Answered, "ask", Question::Asked, SESSION),
];

pub fn table() -> TableDef {
    build("question", Question::ALL, def, &FIRST, &MOVES)
}
