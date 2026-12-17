use super::*;
use crate::picture::PrFlags;
use prw_store::store;

fn conn() -> Db {
    store::open(std::path::Path::new(":memory:")).unwrap()
}

fn draft(key: &str, branch: &str) -> Picture {
    Picture {
        key: key.into(),
        mine: true,
        branch: branch.into(),
        flags: PrFlags {
            draft: true,
            ..PrFlags::default()
        },
        ..Picture::default()
    }
}

fn marked(conn: &Db, key: &str) -> bool {
    Keep::on(conn).note_get(APP_DRAFT, key).unwrap().is_some()
}

#[test]
fn a_draft_of_yours_on_a_noted_repo_and_branch_is_the_apps_and_the_note_goes() {
    let conn = conn();
    Opening::on(&conn).keep("PRJ-1", "orders", "PRJ-1").unwrap();

    Opening::on(&conn)
        .adopt(&draft("orders#9", "PRJ-1"))
        .unwrap();

    assert!(marked(&conn, "orders#9"));
    assert_eq!(Keep::on(&conn).note_get(NOTE, "PRJ-1").unwrap(), None);
}

#[test]
fn a_draft_with_no_note_stays_the_persons_own() {
    let conn = conn();

    Opening::on(&conn)
        .adopt(&draft("orders#9", "PRJ-1"))
        .unwrap();

    assert!(!marked(&conn, "orders#9"));
}

#[test]
fn a_note_for_another_repo_or_branch_marks_nothing_and_stays() {
    let conn = conn();
    Opening::on(&conn).keep("PRJ-1", "orders", "PRJ-1").unwrap();

    Opening::on(&conn)
        .adopt(&draft("billing#9", "PRJ-1"))
        .unwrap();
    Opening::on(&conn)
        .adopt(&draft("orders#9", "PRJ-2"))
        .unwrap();

    assert!(!marked(&conn, "billing#9"));
    assert!(!marked(&conn, "orders#9"));
    assert!(Keep::on(&conn).note_get(NOTE, "PRJ-1").unwrap().is_some());
}

#[test]
fn a_pr_that_is_no_draft_or_not_yours_gets_no_mark() {
    let conn = conn();
    Opening::on(&conn).keep("PRJ-1", "orders", "PRJ-1").unwrap();
    let mut ready = draft("orders#9", "PRJ-1");
    ready.flags.draft = false;
    let mut theirs = draft("orders#8", "PRJ-1");
    theirs.mine = false;

    Opening::on(&conn).adopt(&ready).unwrap();
    Opening::on(&conn).adopt(&theirs).unwrap();

    assert!(!marked(&conn, "orders#9"));
    assert!(!marked(&conn, "orders#8"));
}

#[test]
fn claiming_tells_whether_a_note_was_there_and_removes_it() {
    let conn = conn();
    Opening::on(&conn)
        .keep("PRJ-1@orders", "orders", "PRJ-1")
        .unwrap();

    assert!(Opening::on(&conn).claim("orders", "PRJ-1").unwrap());
    assert!(!Opening::on(&conn).claim("orders", "PRJ-1").unwrap());
}
