use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Pass>().unwrap();
}

#[test]
fn a_pass_that_is_ending_can_be_stopped_by_you_and_asked_again_by_its_session() {
    let links = Pass::Ending.links();
    let by = |event| {
        links
            .iter()
            .find(|link| link.event == event)
            .map(|link| link.by)
    };
    assert_eq!(by(PassEvent::Stop), Some(&[Who::You][..]));
    assert_eq!(by(PassEvent::End), Some(&[Who::ANY_SESSION][..]));
}

#[test]
fn a_review_in_a_state_no_review_has_is_an_error_not_no_review() {
    let mut db = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = crate::registry::Registry::default();
    reg.add(prw_core::state::table_of::<Pass>());
    assert_eq!(Pass::kept(&db, "orders#167").unwrap(), None);
    door::Call {
        tbl: Pass::TABLE,
        key: "orders#167",
        event: "queue",
        by: "app",
        version: None,
        why: None,
        job_kind: None,
    }
    .send(&mut db, &reg, 1_000_000)
    .unwrap();
    assert_eq!(Pass::kept(&db, "orders#167").unwrap(), Some(Pass::Queued));
    db.write(|tx| tx.exec("UPDATE states SET state = 'no_such_state'", []))
        .unwrap();

    let unread = Pass::kept(&db, "orders#167").unwrap_err();

    let said = "its review is in no_such_state, no state of a review";
    assert_eq!(unread.line, said);
}
