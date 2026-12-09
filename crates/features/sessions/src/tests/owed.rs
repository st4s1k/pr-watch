use prw_core::session::Kind;
use prw_store::store;
use prw_store::store::params;

use super::*;
use crate::sessionkey::SessionKey;

fn owed(kind: Kind, step: &str) -> Option<String> {
    let path = std::env::temp_dir().join(format!(
        "prw-owed-{}-{}-{step}",
        std::process::id(),
        kind.word()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let conn = store::open(&path.join("state.db")).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('step', 'PRJ-3', ?1, 1, 100, 'app', 'test')",
        params![step],
    ))
    .unwrap();
    let mut session = Record::new("PRJ-3-orders-work".parse().unwrap());
    session.kind = kind;
    session.key = SessionKey::parse("PRJ-3");
    let items = Owed::of(&session).items(&conn);
    let _ = std::fs::remove_dir_all(&path);
    items
}

#[test]
fn a_plan_session_owes_only_the_read_and_plan_steps() {
    for step in ["read", "plan"] {
        assert!(owed(Kind::Plan, step).is_some(), "{step}");
    }
    for step in ["build", "test"] {
        assert_eq!(owed(Kind::Plan, step), None, "{step}");
        assert!(owed(Kind::Build, step).is_some(), "{step}");
    }
}
