use super::*;
use crate::door::{self, Machine, Moved};
use crate::session::Kind;
use crate::states;
use crate::store::{self, Connection};
use crate::table::{Limit, Owner, Registry};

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
            limit: (!end).then_some(Limit::Wait("it is a light")),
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
    table.check().unwrap();
    sound::<Light>().unwrap();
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
        Machine::<Light>::of("hall", door::Kept::read(conn, "light", "hall").unwrap())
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
