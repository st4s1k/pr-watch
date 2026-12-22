use mockall::predicate::eq;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_pr::engine::PR;
use prw_store::store;
use serde_json::json;

use super::*;

fn listing(hosts: Vec<serde_json::Value>) -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_list().return_const(hosts);
    sessions
}

#[test]
fn an_idle_stray_fix_session_whose_ticket_and_pr_ended_is_ended_once() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, 1000000, 'check', 'merged')",
        prw_store::store::params![PR, "orders#167"],
    ))
    .unwrap();
    let sid: prw_types::SessionId = "PRJ-1-orders-167-fix-owned".parse().unwrap();
    let owned = Record {
        kind: Kind::Fix,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &owned, false).unwrap();

    let now = 1_762_080_000;
    let old = clock::stamp(now - 7200);
    let fresh = clock::stamp(now - 600);
    let hosts = vec![
        json!({"id": "PRJ-1-orders-167-fix", "job": "fix", "ticket": "PRJ-1", "pr": "167", "since": old, "attached": false}),
        json!({"id": "PRJ-1-orders-167-fix-owned", "job": "fix", "ticket": "PRJ-1", "pr": "167", "since": old, "attached": false}),
        json!({"id": "PRJ-1-orders-167-fix", "job": "fix", "ticket": "PRJ-1", "pr": "167", "since": old, "attached": true}),
        json!({"id": "PRJ-1-orders-167-fix", "job": "fix", "ticket": "PRJ-1", "pr": "167", "since": fresh, "attached": false}),
        json!({"id": "PRJ-2-orders-167-fix", "job": "fix", "ticket": "PRJ-2", "pr": "167", "since": old, "attached": false}),
    ];
    let mut sessions = listing(hosts);
    let sid: prw_types::SessionId = "PRJ-1-orders-167-fix".parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));

    let data = json!({"rows": [
        {"key": "PRJ-1", "category": "done"},
        {"key": "PRJ-2", "category": "indeterminate"}
    ]});
    let lines = Strays {
        sessions: &sessions,
        data: &data,
        now,
    }
    .end(&conn);

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("orders#167") && lines[0].contains("idle 2 h"),
        "{lines:?}"
    );
}

#[test]
fn a_failed_sessions_read_ends_no_session() {
    let path = prw_types::fresh_dir("prw-strays-sessions-unread");
    let dir = prw_types::statedir::StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, 1000000, 'check', 'merged')",
        prw_store::store::params![PR, "orders#167"],
    ))
    .unwrap();
    let sid: prw_types::SessionId = "PRJ-1-orders-167-fix".parse().unwrap();
    let owned = Record {
        kind: Kind::Fix,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &owned, false).unwrap();
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let now = 1_762_080_000;
    let mut sessions = listing(vec![json!({
        "id": "PRJ-1-orders-167-fix", "job": "fix", "ticket": "PRJ-1", "pr": "167",
        "since": clock::stamp(now - 7200), "attached": false
    })]);
    sessions.expect_end().never();
    let data = json!({"rows": [{"key": "PRJ-1", "category": "done"}]});
    let (lines, logged) = prw_core::log::captured(|| {
        Strays {
            sessions: &sessions,
            data: &data,
            now,
        }
        .end(&conn)
    });

    assert_eq!(lines, Vec::<String>::new());
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("no such table"), "{logged:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
