use super::*;
use prw_store::store;
use prw_types::clock;

#[test]
fn on_it_clock_uses_later_of_read_and_session_start() {
    let db = std::env::temp_dir().join(format!("prw-thread-clock-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let read_early = clock::parse("2026-12-09T12:11:00Z").unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_early.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        session: &session,
        heard: vec!["f1".into()],
        at: Some(began),
        stopped: false,
    };
    let one = Open {
        id: "f1".into(),
        mark: "f1".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one);
    assert_eq!(owner["kind"], "on it");
    assert_eq!(owner["since"], stamp(began));

    let read_late = clock::parse("2026-12-09T15:24:30Z").unwrap();
    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_late.to_string())
        .unwrap();
    let owner_late = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one);
    assert_eq!(owner_late["kind"], "on it");
    assert_eq!(owner_late["since"], stamp(read_late));
    let _ = std::fs::remove_file(&db);
}

#[test]
fn owner_line_does_not_reuse_first_opening_read_for_reopened_finding() {
    let db = std::env::temp_dir().join(format!("prw-thread-reopen-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &began.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        session: &session,
        heard: vec!["f1".into()],
        at: Some(began),
        stopped: false,
    };
    let reopened = Open {
        id: "f1".into(),
        mark: "f1@2".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &reopened);
    assert_eq!(owner["kind"], "waits");
    let _ = std::fs::remove_file(&db);
}
