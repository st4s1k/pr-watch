use super::*;
use prw_core::sessions::MockSessions;
use prw_store::store;

fn world(name: &str) -> Connection {
    let dir = std::env::temp_dir().join(format!("prw-view-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

fn hosts(ids: &'static [&'static str]) -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(|| {
        ids.iter()
            .map(|id| json!({"id": id, "attached": true}))
            .collect()
    });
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
