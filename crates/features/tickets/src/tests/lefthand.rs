use super::*;
use crate::runparts::RunParts;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;

fn kept(said: Option<&str>) -> Db {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    if let Some(said) = said {
        keep::Keep::on(&conn)
            .note_put(KIND, "API-8155", said)
            .expect("the note");
    }
    conn
}

#[test]
fn a_merged_ticket_with_a_hand_part_says_what_is_yours_and_how_it_ends() {
    let conn = kept(Some("253: check the Job log shows bootstrap-appctl"));
    for step in ["not_yours", "moving_jira", "done"] {
        assert_eq!(
            LeftByHand::task(&conn, "API-8155", Some(step)).as_deref(),
            Some("Yours: check the Job log shows bootstrap-appctl. Then close API-8155 in Jira."),
            "{step}"
        );
    }
}

#[test]
fn a_ticket_with_no_hand_part_says_nothing() {
    assert_eq!(
        LeftByHand::task(&kept(None), "API-8155", Some("done")),
        None
    );
}

#[test]
fn a_ticket_still_being_delivered_says_nothing() {
    let conn = kept(Some("253: check it"));
    assert_eq!(LeftByHand::task(&conn, "API-8155", Some("finishing")), None);
}

#[test]
fn a_hand_part_that_cannot_be_read_keeps_its_note_and_its_claim() {
    let path = fresh_dir("prw-lefthand-unread");
    let dir = StateDir::new(&path);
    let key = "API-8155";
    let mut conn = kept(Some("253: check it"));
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let parts = RunParts::new();
    let run = parts.run(&dir, None);
    let claims = run.claims();
    claims
        .own(&reg, &mut conn, key, BY, "check it", 1_000)
        .unwrap();

    TestDb::hide_note(&conn, KIND, key).unwrap();
    LeftByHand::clear(&claims, &reg, &mut conn, key, 1_060);
    TestDb::show_note(&conn, KIND, key).unwrap();
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(KIND, key)
            .unwrap()
            .as_deref(),
        Some("253: check it")
    );
    assert_eq!(Claims::own_task(&conn, key).as_deref(), Some("check it"));

    LeftByHand::clear(&claims, &reg, &mut conn, key, 1_120);
    assert_eq!(keep::Keep::on(&conn).note_get(KIND, key).unwrap(), None);
    assert_eq!(Claims::own_task(&conn, key), None);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
