//! A state machine as types. A state is an enum; its `links(self)` is an exhaustive match (no `_` arm), so a new
//! state forces its moves and an end state is `&[]`. A move is `link(event, target, by)`. The door's table is built
//! by walking the states and calling `links`: the door, `prw tables` and Health read only that data. One key of a
//! machine, and the one way to send it a move, is the door's `Machine` (`door/machine.rs`).
use std::collections::BTreeSet;

use crate::table::{Row, StateDef, TableDef, Who};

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
pub fn sound<S: State>() -> Result<(), String> {
    let name = S::TABLE;
    let ids: BTreeSet<&str> = S::ALL.iter().map(|state| state.def().id).collect();
    if ids.len() != S::ALL.len() {
        return Err(format!("{name}: two states share an id"));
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
        return Err(format!("{name}: {link:?} has no sender"));
    }
    if let Some(event) = S::Event::ALL
        .iter()
        .find(|event| links.iter().all(|link| link.event != **event))
    {
        return Err(format!("{name}: {event:?} is no link's event"));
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
mod tests {
    use super::*;
    use crate::door::{self, Machine, Moved};
    use crate::session::Kind;
    use crate::states;
    use crate::store::{self, Connection};
    use crate::table::{Owner, Registry};

    states!(Light { Off, On, Broken });
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Flip {
        Press,
        Smash,
        Plug,
    }

    impl Event for Flip {
        const ALL: &'static [Flip] = &[Flip::Press, Flip::Smash, Flip::Plug];

        fn word(self) -> &'static str {
            match self {
                Flip::Press => "press",
                Flip::Smash => "smash",
                Flip::Plug => "plug",
            }
        }
    }

    const YOU: &[Who] = &[Who::You];
    const APP: &[Who] = &[Who::App];

    impl State for Light {
        type Event = Flip;
        const TABLE: &'static str = "light";
        const ALL: &'static [Light] = Light::ALL;

        fn def(self) -> StateDef {
            let waits = |id, word, end| StateDef {
                id,
                word,
                owner: if end {
                    Owner::Nobody
                } else {
                    Owner::Session(Kind::Fix)
                },
                limit: None,
                end,
            };
            match self {
                Light::Off => waits("off", "Off", false),
                Light::On => waits("on", "On", false),
                Light::Broken => waits("broken", "Broken", true),
            }
        }

        fn links(self) -> &'static [Link<Light>] {
            match self {
                Light::Off => const { &[link(Flip::Press, Light::On, YOU)] },
                Light::On => const { &[link(Flip::Press, Light::Off, YOU)] },
                Light::Broken => &[],
            }
        }

        fn first() -> &'static [Link<Light>] {
            const { &[link(Flip::Plug, Light::Off, APP).quiet()] }
        }

        fn shared() -> Vec<(Light, Link<Light>)> {
            vec![
                (Light::Off, link(Flip::Smash, Light::Broken, YOU).quiet()),
                (Light::On, link(Flip::Smash, Light::Broken, YOU)),
                // the state's own Press stays: a shared move with the same event is skipped
                (Light::On, link(Flip::Press, Light::Broken, APP)),
            ]
        }
    }

    #[test]
    fn the_table_walks_every_state_and_lists_the_drawn_moves_first() {
        let table = table_of::<Light>();
        assert_eq!(table.name, "light");
        assert_eq!(table.states.len(), Light::ALL.len());
        let rows: Vec<_> = table
            .rows
            .iter()
            .map(|row| (row.from, row.event, row.to, row.drawn))
            .collect();
        assert_eq!(
            rows,
            [
                (None, "plug", "off", false),
                (Some("off"), "press", "on", true),
                (Some("on"), "press", "off", true),
                (Some("on"), "smash", "broken", true),
                (Some("off"), "smash", "broken", false),
            ]
        );
        assert_eq!(table.check(), Ok(()));
        assert_eq!(sound::<Light>(), Ok(()));
    }

    #[test]
    fn a_state_reads_back_from_the_word_its_row_keeps() {
        for state in Light::ALL {
            assert_eq!(Light::parse(state.def().id), Some(*state));
        }
        assert_eq!(Light::parse("On"), None, "the page's word is not the row's");
        assert_eq!(Light::parse(""), None);
    }

    #[test]
    fn a_machine_advances_through_the_door_as_the_typed_sender() {
        let folder = std::env::temp_dir().join(format!("prw-machine-{}", std::process::id()));
        let mut conn = store::open(&folder.join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Light>());
        let read = |conn: &Connection| {
            Machine::<Light>::of("hall", door::read(conn, "light", "hall").unwrap())
        };

        let fresh = read(&conn);
        assert_eq!(
            (fresh.key(), fresh.state(), fresh.version()),
            ("hall", None, 0)
        );
        assert!(fresh.row().is_none());
        let plugged = fresh
            .advance(Flip::Plug, Who::App)
            .send(&mut conn, &reg, 100);
        assert!(
            matches!(plugged, Ok(Moved::Moved { ref to, version: 1, .. }) if to == "off"),
            "{plugged:?}"
        );

        let off = read(&conn);
        assert_eq!((off.state(), off.version()), (Some(Light::Off), 1));
        let refused = off
            .advance(Flip::Press, Who::Session("fix-7"))
            .send(&mut conn, &reg, 101);
        assert!(refused.is_err(), "a session may not press: {refused:?}");
        let stale = off
            .advance(Flip::Press, Who::You)
            .pinned(Some(7))
            .send(&mut conn, &reg, 102);
        assert!(stale.is_err(), "another version was read: {stale:?}");
        let pressed = off
            .advance(Flip::Press, Who::You)
            .pinned(Some(off.version()))
            .why("the switch")
            .job(Some("lamp"))
            .send(&mut conn, &reg, 103);
        assert!(
            matches!(pressed, Ok(Moved::Moved { ref to, version: 2, ref job, .. }) if to == "on" && job == "lamp-hall-2"),
            "{pressed:?}"
        );
        let on = read(&conn).into_row().unwrap();
        assert_eq!(
            (on.state.as_str(), on.why.as_str(), on.since),
            ("on", "the switch", 103)
        );
        let by: String = conn
            .query_row(
                "SELECT \"by\" FROM moves WHERE tbl = 'light' AND refused = 1 ORDER BY id LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(by, "session:fix-7", "the refused move keeps who sent it");
        drop(conn);
        drop(std::fs::remove_dir_all(folder));
    }
}
