use super::*;
use prw_store::store;

fn kept(said: Option<&str>) -> Connection {
    let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
    if let Some(said) = said {
        keep::Keep::on(&conn)
            .note_put(KIND, "API-5993", said)
            .expect("the note");
    }
    conn
}

#[test]
fn a_merged_ticket_with_a_hand_part_says_what_is_yours_and_how_it_ends() {
    let conn = kept(Some("253: check the Job log shows bootstrap-sbkctl"));
    for step in ["not_yours", "moving_jira", "done"] {
        assert_eq!(
            LeftByHand::task(&conn, "API-5993", Some(step)).as_deref(),
            Some("Yours: check the Job log shows bootstrap-sbkctl. Then close API-5993 in Jira."),
            "{step}"
        );
    }
}

#[test]
fn a_ticket_with_no_hand_part_says_nothing() {
    assert_eq!(
        LeftByHand::task(&kept(None), "API-5993", Some("done")),
        None
    );
}

#[test]
fn a_ticket_still_being_delivered_says_nothing() {
    let conn = kept(Some("253: check it"));
    assert_eq!(LeftByHand::task(&conn, "API-5993", Some("finishing")), None);
}
