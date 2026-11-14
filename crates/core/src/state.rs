//! A state machine as types. A state is an enum; its `links(self)` is an exhaustive match (no `_` arm), so a new
//! state forces its moves and an end state is `&[]`. A move is `link(event, target, by)`. The door's table is built
//! by walking the states and calling `links`: the door, `prw tables` and Health read only that data. One key of a
//! machine, and the one way to send it a move, is the door's `Machine` (`door/machine.rs`).
use std::collections::BTreeSet;

use crate::table::{Row, StateDef, TableDef, Who};
use crate::TableError;

/// A machine's messages: each has the word the table, the logs and the stored rows keep.
pub trait Event: Copy + PartialEq + std::fmt::Debug + 'static {
    const ALL: &'static [Self];

    fn word(self) -> &'static str;
}

/// One move out of a state: the event, the state it leads to and who may send it.
#[derive(Clone, Copy, Debug)]
pub struct Link<S: State> {
    pub event: S::Event,
    pub to: S,
    pub by: &'static [Who<'static>],
    /// False: the Stages picture leaves this move out (the check's merged and closed, the app's picks).
    pub drawn: bool,
}

/// A move the Stages picture draws.
pub const fn link<S: State>(event: S::Event, to: S, by: &'static [Who<'static>]) -> Link<S> {
    Link {
        event,
        to,
        by,
        drawn: true,
    }
}

impl<S: State> Link<S> {
    /// The same move, left out of the picture: too many, or they say nothing a box does not.
    pub const fn quiet(self) -> Link<S> {
        Link {
            event: self.event,
            to: self.to,
            by: self.by,
            drawn: false,
        }
    }
}

/// A machine's states, each with its moves.
pub trait State: Copy + PartialEq + std::fmt::Debug + 'static {
    type Event: Event;

    /// The table's name: its key in the registry and the `tbl` of its rows.
    const TABLE: &'static str;
    /// Every state, in the order the table lists them.
    const ALL: &'static [Self];

    /// The state's id, word, owner, limit and end (an exhaustive match).
    fn def(self) -> StateDef;

    /// The moves out of this state (an exhaustive match; an end state is `&[]`).
    fn links(self) -> &'static [Link<Self>];

    /// The moves of a key with no state yet: each `to` is the state it starts in.
    fn first() -> &'static [Link<Self>];

    /// Moves many states take alike, beside `links`: (the state it leaves, the move). A state that takes the event in
    /// its own `links` keeps its own.
    fn shared() -> Vec<(Self, Link<Self>)> {
        Vec::new()
    }

    /// The state a stored word names, if it names one: read once, where the row comes in.
    fn parse(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|state| state.def().id == id)
    }
}

/// The door's table of a machine: its states, and the rows its `first` and `links` and `shared` say, those the
/// picture draws before those it leaves out.
pub fn table_of<S: State>() -> TableDef {
    let shared = S::shared();
    let mut moves = Vec::new();
    for &from in S::ALL {
        let own = from.links();
        moves.extend(own.iter().map(|link| row(Some(from), link)));
        moves.extend(
            shared
                .iter()
                .filter(|(left, link)| {
                    *left == from && own.iter().all(|kept| kept.event != link.event)
                })
                .map(|(_, link)| row(Some(from), link)),
        );
    }
    moves.sort_by_key(|row| !row.drawn);
    TableDef {
        name: S::TABLE,
        states: S::ALL.iter().map(|state| state.def()).collect(),
        rows: S::first()
            .iter()
            .map(|link| row(None, link))
            .chain(moves)
            .collect(),
        ..TableDef::default()
    }
}

/// Ok when a machine is sound: its states have their own ids, every link has a sender, every event of the machine is
/// some link's, and the table of the walk passes `TableDef::check` (every state reached, every one but an end with a
/// way out). Each machine's own tests call it.
pub fn sound<S: State>() -> Result<(), TableError> {
    let name = S::TABLE;
    let ids: BTreeSet<&str> = S::ALL.iter().map(|state| state.def().id).collect();
    if ids.len() != S::ALL.len() {
        return Err(TableError::SharedId(name.to_string()));
    }
    let links: Vec<Link<S>> = S::first()
        .iter()
        .copied()
        .chain(
            S::ALL
                .iter()
                .flat_map(|state| state.links().iter().copied()),
        )
        .chain(S::shared().into_iter().map(|(_, link)| link))
        .collect();
    if let Some(link) = links.iter().find(|link| link.by.is_empty()) {
        return Err(TableError::NoSender {
            table: name.to_string(),
            link: format!("{link:?}"),
        });
    }
    if let Some(event) = S::Event::ALL
        .iter()
        .find(|event| links.iter().all(|link| link.event != **event))
    {
        return Err(TableError::NoLinkEvent {
            table: name.to_string(),
            event: format!("{event:?}"),
        });
    }
    table_of::<S>().check()
}

fn row<S: State>(from: Option<S>, link: &Link<S>) -> Row {
    Row {
        from: from.map(|state| state.def().id),
        event: link.event.word(),
        to: link.to.def().id,
        by: link.by,
        drawn: link.drawn,
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
