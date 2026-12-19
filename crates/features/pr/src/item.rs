use prw_core::events;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, Owner, StateDef, TableDef, Who};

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

fn def(state: Item) -> StateDef {
    match state {
        Item::Open => StateDef::waits(
            "open",
            "Open",
            Mover::Session {
                kind: Kind::Fix,
                limit: Limit::Wait("the fix session takes it"),
                to: "done",
            },
        ),
        Item::Asked => StateDef::waits(
            "asked",
            "Asked",
            Mover::Session {
                kind: Kind::Review,
                limit: Limit::reread(10, "pr_ended"),
                to: "done",
            },
        ),
        Item::Debating => StateDef::waits(
            "debating",
            "Debating",
            Mover::Session {
                kind: Kind::Review,
                limit: Limit::reread(30, "pr_ended"),
                to: "done",
            },
        ),
        Item::Agreed => StateDef::waits(
            "agreed",
            "Agreed",
            Mover::Session {
                kind: Kind::Fix,
                limit: Limit::Wait("the fix session fixes it"),
                to: "done",
            },
        ),
        Item::FixedLocally => StateDef::waits(
            "fixed_locally",
            "Fixed locally",
            Mover::Session {
                kind: Kind::Fix,
                limit: Limit::Wait("the fix session stages it"),
                to: "done",
            },
        ),
        Item::Staged => StateDef::waits(
            "staged",
            "Staged",
            Mover::Check {
                owner: Owner::App,
                fact: "pushed",
                limit: Limit::Wait("the push takes it"),
            },
        ),
        Item::Pushed => StateDef::waits(
            "pushed",
            "Pushed",
            Mover::Check {
                owner: Owner::App,
                fact: "read_in_review",
                limit: Limit::Wait("the review reads it"),
            },
        ),
        Item::Done => StateDef::over("done", "Done"),
        Item::NotRelevant => StateDef::over("not_relevant", "Not relevant"),
        Item::LeftAsIs => StateDef::over("left_as_is", "Left as is"),
        Item::YourCall => StateDef::waits(
            "your_call",
            "Your call",
            Mover::You {
                press: "pick",
                limit: Limit::Remind,
            },
        ),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const APP: &[Who] = &[Who::App];
const YOU: &[Who] = &[Who::You];
const SESSION_OR_YOU: &[Who] = &[Who::ANY_SESSION, Who::You];
const SESSION_OR_APP: &[Who] = &[Who::ANY_SESSION, Who::App];

const WAITS_FOR_VERDICT: [Item; 3] = [Item::Open, Item::Asked, Item::Debating];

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
                        link(ItemEvent::Edited, Item::Done, SESSION),
                        link(ItemEvent::NotFound, Item::Done, SESSION),
                    ]
                }
            }
            Item::FixedLocally => {
                const {
                    &[
                        link(ItemEvent::Stage, Item::Staged, SESSION),
                        link(ItemEvent::Applied, Item::Done, SESSION),
                        link(ItemEvent::NotFound, Item::Done, SESSION),
                        link(ItemEvent::Unstage, Item::Open, APP),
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
            Item::Done | Item::NotRelevant | Item::LeftAsIs => {
                const { &[link(ItemEvent::Reopen, Item::Open, YOU)] }
            }
            Item::YourCall => const { &[link(ItemEvent::Pick, Item::Agreed, YOU)] },
        }
    }

    fn first() -> &'static [Link<Item>] {
        const { &[link(ItemEvent::Found, Item::Open, SESSION_OR_APP)] }
    }

    fn shared() -> Vec<(Item, Link<Item>)> {
        let settled = WAITS_FOR_VERDICT.into_iter().flat_map(|from| {
            let verdicts = VERDICTS.map(|(event, to)| link(event, to, SESSION_OR_YOU));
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
