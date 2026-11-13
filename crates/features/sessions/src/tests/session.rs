use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert_eq!(prw_core::state::sound::<Session>(), Ok(()));
}

#[test]
fn the_table_is_whole() {
    table().check().unwrap();
}

#[test]
fn a_state_past_its_time_is_overdue_and_one_without_a_time_never_is() {
    let minutes = |count: i64| count * 60;
    assert!(
        !overdue("idle", 0, minutes(30)),
        "the limit itself is not past it"
    );
    assert!(overdue("idle", 0, minutes(30) + 1));
    assert!(!overdue("starting", 0, minutes(10)));
    assert!(overdue("starting", 0, minutes(10) + 1));
    for waits_long in ["working", "waits_for_approval", "ended", "unheard-of"] {
        assert!(!overdue(waits_long, 0, minutes(60 * 24)), "{waits_long}");
    }
}
