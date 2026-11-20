//! An item of a PR: a finding, a teammate's comment, a handed change or a failing check. It has its own state.
use prw_core::events;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Owner, StateDef, TableDef, Who};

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

events!(
    /// An item's messages: every word the `item` table holds as an event.
    ItemEvent {
        Found = "found",
        Ask = "ask",
        Round = "round",
        Debate = "debate",
        Agree = "agree",
        NotRelevant = "not_relevant",
        Leave = "leave",
        YourCall = "your_call",
        MarkDone = "mark_done",
        Carried = "carried",
        NotFound = "not_found",
        Fixed = "fixed",
        Edited = "edited",
        Stage = "stage",
        Applied = "applied",
        Push = "push",
        Unstage = "unstage",
        Read = "read",
        Pick = "pick",
        PrEnded = "pr_ended",
        Reopen = "reopen",
    }
);

const fn waits(id: &'static str, word: &'static str, owner: Owner, limit: Limit) -> StateDef {
    StateDef {
        id,
        word,
        owner,
        limit: Some(limit),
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
        Item::Open => waits(
            "open",
            "Open",
            Owner::Session(Kind::Fix),
            Limit::Wait("the fix session takes it"),
        ),
        Item::Asked => waits(
            "asked",
            "Asked",
            Owner::Session(Kind::Review),
            Limit::reread(10, "pr_ended"),
        ),
        Item::Debating => waits(
            "debating",
            "Debating",
            Owner::Session(Kind::Review),
            Limit::reread(30, "pr_ended"),
        ),
        Item::Agreed => waits(
            "agreed",
            "Agreed",
            Owner::Session(Kind::Fix),
            Limit::Wait("the fix session fixes it"),
        ),
        Item::FixedLocally => waits(
            "fixed_locally",
            "Fixed locally",
            Owner::Session(Kind::Fix),
            Limit::Wait("the fix session stages it"),
        ),
        Item::Staged => waits(
            "staged",
            "Staged",
            Owner::App,
            Limit::Wait("the push takes it"),
        ),
        Item::Pushed => waits(
            "pushed",
            "Pushed",
            Owner::App,
            Limit::Wait("the review reads it"),
        ),
        Item::Done => over("done", "Done"),
        Item::NotRelevant => over("not_relevant", "Not relevant"),
        Item::LeftAsIs => over("left_as_is", "Left as is"),
        Item::YourCall => waits("your_call", "Your call", Owner::You, Limit::Remind),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const APP: &[Who] = &[Who::App];
const YOU: &[Who] = &[Who::You];
const SESSION_OR_YOU: &[Who] = &[Who::ANY_SESSION, Who::You];
const SESSION_OR_APP: &[Who] = &[Who::ANY_SESSION, Who::App];

/// The states that wait for the review's verdict.
const WAITS_FOR_VERDICT: [Item; 3] = [Item::Open, Item::Asked, Item::Debating];

/// The review's verdicts, the same from every state that waits for one.
const VERDICTS: [(ItemEvent, Item); 5] = [
    (ItemEvent::Debate, Item::Debating),
    (ItemEvent::Agree, Item::Agreed),
    (ItemEvent::NotRelevant, Item::NotRelevant),
    (ItemEvent::Leave, Item::LeftAsIs),
    (ItemEvent::YourCall, Item::YourCall),
];

impl State for Item {
    type Event = ItemEvent;
    const TABLE: &'static str = "item";
    const ALL: &'static [Item] = Item::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Item>] {
        match self {
            Item::Open => const { &[link(ItemEvent::Ask, Item::Asked, SESSION)] },
            // its ways out are the review's verdicts, in `shared`
            Item::Asked => &[],
            Item::Debating => {
                const {
                    &[
                        link(ItemEvent::Round, Item::Debating, SESSION_OR_YOU),
                        link(ItemEvent::Ask, Item::Asked, SESSION),
                    ]
                }
            }
            Item::Agreed => {
                const {
                    &[
                        link(ItemEvent::Fixed, Item::FixedLocally, SESSION),
                        link(ItemEvent::MarkDone, Item::Done, YOU),
                        // A finding about the description is closed by the edit of the description: it is not in
                        // the commit.
                        link(ItemEvent::Edited, Item::Done, SESSION),
                        // A later pass that no longer finds an agreed finding: its fix is in (a description edit
                        // leaves no commit).
                        link(ItemEvent::NotFound, Item::Done, SESSION),
                    ]
                }
            }
            Item::FixedLocally => {
                const {
                    &[
                        link(ItemEvent::Stage, Item::Staged, SESSION),
                        // A fix that is no commit (a file outside the repo): there is nothing to stage and push.
                        link(ItemEvent::Applied, Item::Done, SESSION),
                        // A later pass reads a head that holds the fix, pushed by someone else, with nothing staged.
                        link(ItemEvent::NotFound, Item::Done, SESSION),
                    ]
                }
            }
            Item::Staged => {
                const {
                    &[
                        link(ItemEvent::Push, Item::Pushed, APP),
                        link(ItemEvent::Unstage, Item::Open, APP),
                    ]
                }
            }
            Item::Pushed => const { &[link(ItemEvent::Read, Item::Done, SESSION_OR_APP)] },
            // Your mark on the card taken off: a finding you settled is open again.
            Item::Done | Item::NotRelevant | Item::LeftAsIs => {
                const { &[link(ItemEvent::Reopen, Item::Open, YOU)] }
            }
            Item::YourCall => const { &[link(ItemEvent::Pick, Item::Agreed, YOU)] },
        }
    }

    fn first() -> &'static [Link<Item>] {
        const { &[link(ItemEvent::Found, Item::Open, SESSION_OR_APP)] }
    }

    /// The verdicts and the ways the review closes a finding, from every state that waits for a verdict, and the PR
    /// that ended, from every state that goes on.
    fn shared() -> Vec<(Item, Link<Item>)> {
        let settled = WAITS_FOR_VERDICT.into_iter().flat_map(|from| {
            let verdicts = VERDICTS.map(|(event, to)| link(event, to, SESSION_OR_YOU));
            // A finding the review closes leaves at once: your mark, the push that carries its fix, a pass that no
            // longer finds it.
            let closed = [
                link(ItemEvent::MarkDone, Item::Done, YOU),
                link(ItemEvent::Carried, Item::Done, APP),
                link(ItemEvent::NotFound, Item::Done, SESSION),
            ];
            verdicts.into_iter().chain(closed).map(move |to| (from, to))
        });
        let ended = Item::ALL
            .iter()
            .filter(|state| !def(**state).end)
            .map(|&from| (from, link(ItemEvent::PrEnded, Item::Done, APP)));
        settled.chain(ended).collect()
    }
}

impl Item {
    /// Done, not relevant or left as is: nothing more happens to the item unless you reopen it.
    pub fn has_ended(self) -> bool {
        def(self).end
    }
}

pub fn table() -> TableDef {
    table_of::<Item>()
}

#[cfg(test)]
#[path = "tests/item.rs"]
mod tests;
