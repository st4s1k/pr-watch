use prw_pr::engine::{BRANCH_DELETED, MERGED_GONE};
use prw_pr::pictureshelf::PictureShelf;
use prw_store::store;

use super::*;

const KEY: &str = "orders#167";

fn db() -> Db {
    store::open(std::path::Path::new(":memory:")).unwrap()
}

fn notes(conn: &Db) -> MergeNotes {
    MergeNotes::of(conn, KEY, &Picture::default(), &PictureShelf::new()).unwrap()
}

#[test]
fn the_removed_note_marks_the_branch_gone() {
    let conn = db();
    assert!(!notes(&conn).branch.gone);
    keep::Keep::on(&conn)
        .note_put(MERGED_GONE, KEY, "1")
        .unwrap();
    assert!(notes(&conn).branch.gone);
}

#[test]
fn the_branch_deleted_note_marks_the_branch_deleted() {
    let conn = db();
    assert!(!notes(&conn).branch.deleted);
    keep::Keep::on(&conn)
        .note_put(BRANCH_DELETED, KEY, "1")
        .unwrap();
    assert!(notes(&conn).branch.deleted);
}
