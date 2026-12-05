use std::collections::BTreeSet;

use crate::table::{Row, StateDef, TableDef, Who};
use crate::TableError;

pub trait Event: Copy + PartialEq + std::fmt::Debug + 'static {
    const ALL: &'static [Self];

    fn word(self) -> &'static str;
}

#[derive(Clone, Copy, Debug)]
pub struct Link<S: State> {
    pub event: S::Event,
    pub to: S,
    pub by: &'static [Who<'static>],
    pub drawn: bool,
}

pub const fn link<S: State>(event: S::Event, to: S, by: &'static [Who<'static>]) -> Link<S> {
    Link {
        event,
        to,
        by,
        drawn: true,
    }
}

impl<S: State> Link<S> {
    #[must_use]
    pub const fn quiet(self) -> Link<S> {
        Link {
            event: self.event,
            to: self.to,
            by: self.by,
            drawn: false,
        }
    }
}

pub trait State: Copy + PartialEq + std::fmt::Debug + 'static {
    type Event: Event;

    const TABLE: &'static str;
    const ALL: &'static [Self];

    fn def(self) -> StateDef;

    fn links(self) -> &'static [Link<Self>];

    fn first() -> &'static [Link<Self>];

    fn shared() -> Vec<(Self, Link<Self>)> {
        Vec::new()
    }

    fn parse(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|state| state.def().id == id)
    }
}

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
