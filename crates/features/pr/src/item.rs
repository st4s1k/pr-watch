//! An item of a PR: a finding, a teammate's comment, a handed change or a failing check. It has its own state.
use prw_core::session::Kind;
use prw_core::states;
use prw_core::table::{build, First, Move, Owner, StateDef, TableDef, Who};

states!(Item {
    Open,
    Asked,
    Debating,
    Agreed,
    FixedLocally,
    Staged,
    Pushed,
    Done,
    NotRelevant,
    LeftAsIs,
    YourCall,
});

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Option<u32>) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    }
}

const fn over(id: &'static str, word: &'static str) -> StateDef {
    StateDef {
        id,
        word,
        owner: Owner::Nobody,
        limit: None,
        end: true,
    }
}

fn def(state: Item) -> StateDef {
    match state {
        Item::Open => waits("open", "Open", Owner::Session(Kind::Fix), None),
        Item::Asked => waits("asked", "Asked", Owner::Session(Kind::Review), Some(10)),
        Item::Debating => waits(
            "debating",
            "Debating",
            Owner::Session(Kind::Review),
            Some(30),
        ),
        Item::Agreed => waits("agreed", "Agreed", Owner::Session(Kind::Fix), None),
        Item::FixedLocally => waits(
            "fixed_locally",
            "Fixed locally",
            Owner::Session(Kind::Fix),
            None,
        ),
        Item::Staged => waits("staged", "Staged", Owner::App, None),
        Item::Pushed => waits("pushed", "Pushed", Owner::App, None),
        Item::Done => over("done", "Done"),
        Item::NotRelevant => over("not_relevant", "Not relevant"),
        Item::LeftAsIs => over("left_as_is", "Left as is"),
        Item::YourCall => waits("your_call", "Your call", Owner::You, None),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const APP: &[Who] = &[Who::App];
const YOU: &[Who] = &[Who::You];
const SESSION_OR_YOU: &[Who] = &[Who::ANY_SESSION, Who::You];
const SESSION_OR_APP: &[Who] = &[Who::ANY_SESSION, Who::App];

const FIRST: [First<Item>; 1] = [("found", Item::Open, SESSION_OR_APP)];

/// The review's verdicts, the same from every state that waits for one.
const VERDICTS: [(&str, Item); 5] = [
    ("debate", Item::Debating),
    ("agree", Item::Agreed),
    ("not_relevant", Item::NotRelevant),
    ("leave", Item::LeftAsIs),
    ("your_call", Item::YourCall),
];

fn moves() -> Vec<Move<Item>> {
    let mut rows: Vec<Move<Item>> = vec![
        (Item::Open, "ask", Item::Asked, SESSION),
        (Item::Debating, "round", Item::Debating, SESSION_OR_YOU),
        (Item::Debating, "ask", Item::Asked, SESSION),
        (Item::Agreed, "fixed", Item::FixedLocally, SESSION),
        (Item::Agreed, "mark_done", Item::Done, YOU),
        // A finding about the description is closed by the edit of the description: it is not in the commit.
        (Item::Agreed, "edited", Item::Done, SESSION),
        // A later pass that no longer finds an agreed finding: its fix is in (a description edit leaves no commit).
        (Item::Agreed, "not_found", Item::Done, SESSION),
        (Item::FixedLocally, "stage", Item::Staged, SESSION),
        // A fix that is no commit (a file outside the repo): there is nothing to stage and push.
        (Item::FixedLocally, "applied", Item::Done, SESSION),
        (Item::Staged, "push", Item::Pushed, APP),
        (Item::Staged, "unstage", Item::Open, APP),
        (Item::Pushed, "read", Item::Done, SESSION_OR_APP),
        (Item::YourCall, "pick", Item::Agreed, YOU),
    ];
    for from in [Item::Open, Item::Asked, Item::Debating] {
        for (event, to) in VERDICTS {
            rows.push((from, event, to, SESSION_OR_YOU));
        }
        // A finding the review closes leaves at once: your mark, the push that carries its fix, a pass that no
        // longer finds it (the PR merged or closed is `pr_ended`, below).
        rows.push((from, "mark_done", Item::Done, YOU));
        rows.push((from, "carried", Item::Done, APP));
        rows.push((from, "not_found", Item::Done, SESSION));
    }
    for from in Item::ALL.iter().filter(|state| !def(**state).end) {
        rows.push((*from, "pr_ended", Item::Done, APP));
    }
    // Your mark on the card taken off: a finding you settled is open again.
    for from in [Item::Done, Item::NotRelevant, Item::LeftAsIs] {
        rows.push((from, "reopen", Item::Open, YOU));
    }
    rows
}

pub fn table() -> TableDef {
    build("item", Item::ALL, def, &FIRST, &moves())
}
