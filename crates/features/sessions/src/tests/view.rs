use super::*;
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_types::fresh_dir;

fn world(name: &str) -> Db {
    let dir = fresh_dir(&format!("prw-view-{name}"));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let record = Record {
        host: Some(sid.clone()),
        pr: "orders#167".into(),
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    Record::set_state(&mut conn, &sid, crate::Session::Working).unwrap();
    conn
}

pub(crate) fn hosts(ids: &[&str]) -> MockSessions {
    let list: Vec<Value> = ids
        .iter()
        .map(|id| json!({"id": id, "attached": true}))
        .collect();
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(move || list.clone());
    sessions
}

#[test]
fn a_live_host_takes_the_state_of_its_record() {
    let conn = world("live");
    let sessions = hosts(&["fix-orders-167"]);

    let live = View::of(&sessions, &conn).live().unwrap();

    assert_eq!(live.len(), 1);
    assert_eq!(live[0]["id"], "fix-orders-167");
    assert_eq!(live[0]["state"], "working");
}

#[test]
fn a_host_no_record_owns_is_rogue_and_counts_in_the_badge() {
    let conn = world("rogue");
    let sessions = hosts(&["fix-orders-167", "stray-1"]);

    let view = View::of(&sessions, &conn);
    let sheet = view.sheet().unwrap();

    let stray = sheet.iter().find(|one| one["id"] == "stray-1").unwrap();
    assert_eq!(stray["rogue"], true);
    assert_eq!(stray["state"], "unknown");
    let ours = sheet
        .iter()
        .find(|one| one["id"] == "fix-orders-167")
        .unwrap();
    assert_eq!(
        (ours["live"].clone(), ours["attached"].clone()),
        (json!(true), json!(true))
    );
    assert_eq!(view.badge().unwrap(), json!({"live": 1, "rogue": 1}));
}

fn keep(conn: &mut Db, id: &str, host: Option<&str>, state: crate::Session) {
    let sid: prw_types::SessionId = id.parse().unwrap();
    let record = Record {
        pr: format!("orders#{id}"),
        ..Record::new(sid.clone())
    };
    Record::claim(conn, &record, false).unwrap();
    Record::set_state(conn, &sid, state).unwrap();
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET host = ?2 WHERE id = ?1",
            store::params![id, host.unwrap_or_default()],
        )
    })
    .unwrap();
}

fn empty(name: &str) -> Db {
    let dir = fresh_dir(&format!("prw-view-{name}"));
    store::open(&dir.join("pr-watch.db")).unwrap()
}

#[test]
fn the_badge_counts_the_running_sessions_and_reads_no_ended_record() {
    let mut conn = empty("badge");
    for number in 0..200 {
        let id = format!("old-{number}");
        keep(&mut conn, &id, Some(&id), crate::Session::Ended);
    }
    for id in ["fix-1", "fix-2", "fix-gone"] {
        keep(&mut conn, id, Some(id), crate::Session::Working);
    }
    let sessions = hosts(&["fix-1", "fix-2", "stray-1"]);

    Loads::reset();
    let badge = View::of(&sessions, &conn).badge().unwrap();

    assert_eq!(badge, json!({"live": 2, "rogue": 1}));
    assert_eq!(Loads::count(Load::Sessions), 0);
}

fn mixed(name: &str) -> (Db, MockSessions) {
    let mut conn = empty(name);
    let states: Vec<String> = crate::Session::ALL
        .iter()
        .map(|state| format!("in-{}", state.id().replace('_', "-")))
        .collect();
    for (id, state) in states.iter().zip(crate::Session::ALL) {
        keep(&mut conn, id, Some(id), *state);
    }
    keep(
        &mut conn,
        "second",
        Some("in-working"),
        crate::Session::Idle,
    );
    keep(&mut conn, "no-host", None, crate::Session::Working);
    keep(&mut conn, "gone", Some("gone"), crate::Session::Working);
    let running: Vec<&str> = states
        .iter()
        .map(String::as_str)
        .chain(["stray-1"])
        .collect();
    (conn, hosts(&running))
}

#[test]
fn the_badge_and_the_rogue_rows_are_those_of_the_sheet() {
    let (conn, sessions) = mixed("mixed");
    let view = View::of(&sessions, &conn);

    let sheet = view.sheet().unwrap();
    let (rogues, ours): (Vec<Value>, Vec<Value>) =
        sheet.into_iter().partition(|one| one["rogue"] == true);
    let live = ours.iter().filter(|one| one["live"] == true).count();

    let row = |id: &str| {
        json!({
            "id": id, "attached": true, "live": true, "rogue": true, "state": "unknown",
        })
    };
    assert_eq!(rogues, [row("in-ended"), row("stray-1")]);
    assert_eq!(view.rogues().unwrap(), rogues);
    assert_eq!(live, crate::Session::ALL.len());
    assert_eq!(view.badge().unwrap(), json!({"live": live, "rogue": 2}));
}

#[test]
fn an_id_stands_as_ours_rogue_or_not_running() {
    let (conn, sessions) = mixed("standing");
    let view = View::of(&sessions, &conn);

    for (id, standing) in [
        ("in-working", Standing::Ours),
        ("second", Standing::Ours),
        ("in-ended", Standing::Rogue),
        ("stray-1", Standing::Rogue),
        ("no-host", Standing::NotRunning),
        ("gone", Standing::NotRunning),
        ("never", Standing::NotRunning),
    ] {
        assert_eq!(view.standing(id).unwrap(), standing, "{id}");
    }
}

#[test]
fn an_ended_record_that_cannot_be_read_hides_no_rogue() {
    let mut conn = empty("unread");
    keep(&mut conn, "old-1", None, crate::Session::Ended);
    conn.write(|tx| tx.exec("UPDATE sessions SET kind = 'unheard-of'", []))
        .unwrap();
    let sessions = hosts(&["stray-1"]);
    let view = View::of(&sessions, &conn);

    assert!(Record::all(&conn).is_err());
    assert_eq!(view.rogues().unwrap().len(), 1);
    assert_eq!(view.badge().unwrap(), json!({"live": 0, "rogue": 1}));
}
