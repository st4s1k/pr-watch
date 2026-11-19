use super::*;
use crate::record::Record;
use prw_core::session::Kind;
use prw_core::{keep, store};

fn world(name: &str) -> (Connection, StateDir) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-owner-{}-{name}", std::process::id())),
    );
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    (conn, dir)
}

fn place() -> Owner<'static> {
    Owner::of("orders#167", "ZZZ-1", "zzz-branch")
}

#[test]
fn held_and_by_name_the_same_holds() {
    let (mut conn, dir) = world("holds");
    let at = |conn: &Connection| (place().held(conn, &dir), place().by(conn, &dir));

    let (held, by) = at(&conn);
    assert!(held.is_none() && by.is_none());

    keep::Keep::on(&conn)
        .note_put("claim", "orders#167", "a terminal")
        .unwrap();
    let (held, by) = at(&conn);
    assert_eq!(by.as_deref(), Some("a terminal"));
    assert!(held.unwrap().contains("claimed by a terminal"));

    // a claim by a PR Watch session of the PR is that session's own record: it holds nothing
    let session = Record {
        id: "fix-orders-167-1".into(),
        kind: Kind::Fix,
        pr: "orders#167".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &session, false).unwrap();
    keep::Keep::on(&conn)
        .note_put("claim", "orders#167", "fix-orders-167-1")
        .unwrap();
    let (held, by) = at(&conn);
    assert!(held.is_none() && by.is_none());

    keep::Keep::on(&conn)
        .note_del("claim", "orders#167")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put("ticket-claim", "ZZZ-1", r#"{"by":"x","at":""}"#)
        .unwrap();
    let (held, by) = at(&conn);
    assert!(held.is_some() && by.as_deref() == Some("x"));
    drop(std::fs::remove_dir_all(&*dir));
}
