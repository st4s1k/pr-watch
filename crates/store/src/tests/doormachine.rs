use crate::door::{self, Machine, Moved};
use crate::registry::Registry;
use crate::store::{self, Db};
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Event, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, StateDef, Who};
use prw_types::failure::Failure;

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
        match self {
            Light::Off => StateDef::waits(
                "off",
                "Off",
                Mover::Session {
                    kind: Kind::Fix,
                    limit: Limit::Wait("it is a light"),
                    to: "broken",
                },
            ),
            Light::On => StateDef::waits(
                "on",
                "On",
                Mover::Session {
                    kind: Kind::Fix,
                    limit: Limit::Wait("it is a light"),
                    to: "broken",
                },
            ),
            Light::Broken => StateDef::over("broken", "Broken"),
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
            (Light::On, link(Flip::Press, Light::Broken, APP)),
        ]
    }
}

#[test]
fn a_machine_advances_through_the_door_as_the_typed_sender() {
    let folder = std::env::temp_dir().join(format!("prw-machine-{}", std::process::id()));
    let mut conn = store::open(&folder.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Light>());
    let read =
        |conn: &Db| Machine::<Light>::of("hall", door::Kept::read(conn, "light", "hall").unwrap());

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
    let on = read(&conn).row().cloned().unwrap();
    assert_eq!(
        (on.state.as_str(), on.why.as_str(), on.since),
        ("on", "the switch", 103)
    );
    let by: String = conn
        .rx()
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

#[test]
fn an_automated_move_with_an_old_version_writes_nothing() {
    let folder = std::env::temp_dir().join(format!("prw-stale-{}", std::process::id()));
    let mut conn = store::open(&folder.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Light>());
    let read = |conn: &Db| Machine::<Light>::read(conn, "porch").unwrap();
    read(&conn)
        .advance(Flip::Plug, Who::App)
        .send(&mut conn, &reg, 100)
        .unwrap();
    let first = read(&conn);
    let second = read(&conn);
    first
        .advance(Flip::Smash, Who::You)
        .send(&mut conn, &reg, 101)
        .unwrap();
    let moves = |conn: &Db| -> i64 {
        conn.rx()
            .query_row("SELECT COUNT(*) FROM moves", [], |row| row.get(0))
            .unwrap()
    };
    let before = moves(&conn);

    let late = second
        .advance(Flip::Press, Who::You)
        .send(&mut conn, &reg, 102);

    assert!(
        late.as_ref().is_err_and(Failure::is_stale),
        "a stale move is an error its caller sees: {late:?}"
    );
    let kept = read(&conn).row().cloned().unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.version, kept.since),
        ("broken", 2, 101)
    );
    assert_eq!(moves(&conn), before, "no move row, not even a refused one");
    drop(conn);
    drop(std::fs::remove_dir_all(folder));
}
