use super::*;
use std::path::Path;

fn note(conn: &Db, commit: &str, paths: &[&str]) -> Result<(), Failure> {
    let paths: Vec<String> = paths.iter().map(ToString::to_string).collect();
    SessionReads::note_paths(conn, "session-1", "acme/harbor", commit, &paths)
}

fn kept(conn: &Db) -> Vec<(String, String)> {
    SessionReads::reads_of(conn, "session-1")
        .into_iter()
        .flat_map(|(repo, paths)| {
            assert_eq!(repo, "acme/harbor");
            paths
        })
        .collect()
}

#[test]
fn read_paths_are_read_and_written_under_one_lock() {
    let db = store::open(Path::new(":memory:")).unwrap();
    let start = db.read_locks();
    keep::Keep::on(&db).note_put("plain", "one", "v").unwrap();
    let bare = db.read_locks() - start;

    let start = db.read_locks();
    note(&db, "c1", &["a.md"]).unwrap();

    assert_eq!(db.read_locks() - start, bare);
}

#[test]
fn two_notes_keep_both_paths_and_a_path_keeps_its_first_commit() {
    let db = store::open(Path::new(":memory:")).unwrap();

    note(&db, "c1", &["a.md"]).unwrap();
    note(&db, "c2", &["a.md", "b.md"]).unwrap();

    assert_eq!(
        kept(&db),
        [("a.md".into(), "c1".into()), ("b.md".into(), "c2".into())]
    );
}

#[test]
fn a_note_that_is_not_json_is_replaced_by_the_new_paths() {
    let db = store::open(Path::new(":memory:")).unwrap();
    keep::Keep::on(&db)
        .note_put(SESSION_READS, "session-1", "not json")
        .unwrap();

    note(&db, "c1", &["a.md"]).unwrap();

    assert_eq!(kept(&db), [("a.md".into(), "c1".into())]);
}

#[test]
fn a_note_that_cannot_be_read_keeps_its_paths() {
    let db = store::open(Path::new(":memory:")).unwrap();
    note(&db, "c1", &["a.md"]).unwrap();
    db.write(|tx| tx.exec("UPDATE serve SET value = CAST(value AS BLOB)", []))
        .unwrap();

    let failed = note(&db, "c2", &["b.md"]);

    db.write(|tx| tx.exec("UPDATE serve SET value = CAST(value AS TEXT)", []))
        .unwrap();
    assert!(failed.is_err());
    assert_eq!(kept(&db), [("a.md".into(), "c1".into())]);
}
