use super::*;
use prw_store::store;

#[test]
fn old_form_told_and_toldat_reads_every_mark_at_that_time() {
    let dir = prw_types::statedir::StateDir::new(prw_types::fresh_dir("prw-tell-old-form"));
    let conn = store::open(&dir.db()).unwrap();
    let tell = Tell::of("fix-1", "orders#167");
    let note = tell.note();
    keep::Keep::on(&conn)
        .note_put(TOLD, &note, "f1,f2")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(TOLD_AT, &note, "1700000000")
        .unwrap();

    let heard = tell.read_heard(&conn).unwrap();

    assert_eq!(heard.at("f1"), Some(1_700_000_000));
    assert_eq!(heard.at("f2"), Some(1_700_000_000));
    assert_eq!(heard.at("f3"), None);
}
