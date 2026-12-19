use super::*;

#[test]
fn the_fix_branch_counts_up() {
    assert_eq!(Reopen::next_fix("PRJ-1"), "PRJ-1-fix");
    assert_eq!(Reopen::next_fix("PRJ-1-fix"), "PRJ-1-fix-2");
    assert_eq!(Reopen::next_fix("PRJ-1-fix-2"), "PRJ-1-fix-3");
}

#[test]
fn restart_drops_this_tickets_part_notes_and_keeps_other_tickets_notes() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let keep = prw_store::keep::Keep::on(&conn);
    keep.note_put(
        "ticket-part",
        "PRJ-4@payments",
        r#"{"built":true,"ended":""}"#,
    )
    .unwrap();
    keep.note_put(
        "ticket-part",
        "PRJ-40@payments",
        r#"{"built":true,"ended":""}"#,
    )
    .unwrap();

    Reopen {
        state_dir: &StateDir::new("/nowhere"),
        key: "PRJ-4",
    }
    .restart(&mut conn)
    .unwrap();

    let keep = prw_store::keep::Keep::on(&conn);
    assert_eq!(
        keep.note_get("ticket-part", "PRJ-4@payments").unwrap(),
        None
    );
    assert!(keep
        .note_get("ticket-part", "PRJ-40@payments")
        .unwrap()
        .is_some());
}
