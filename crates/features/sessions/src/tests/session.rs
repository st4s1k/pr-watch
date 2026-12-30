use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert!(matches!(prw_core::state::sound::<Session>(), Ok(())));
}

#[test]
fn the_table_is_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    let table = registry.table("session").expect("session table registered");
    assert_eq!(table.name, "session");
    assert_eq!(table.states.len(), Session::ALL.len());
    assert!(matches!(table.check(), Ok(())));
}

#[test]
fn idle_counts_awake_minutes() {
    let settings = Settings::from(serde_json::json!({}));
    let minutes = |count: i64| count * 60;
    let wake = minutes(40);
    prw_types::uncounted::paused(true, minutes(5));
    prw_types::uncounted::paused(false, minutes(25));
    assert!(
        !Session::overdue("idle", 0, wake, &settings),
        "40 minutes with 20 asleep are 20 awake"
    );
    assert!(Session::overdue("idle", 0, minutes(50) + 1, &settings));
    assert_eq!(
        Session::closes_at("idle", 0, wake, &settings),
        Some(minutes(30) + minutes(20)),
        "the close is 20 minutes later than the table's 30"
    );
}

#[test]
fn a_state_past_its_time_is_overdue_and_one_without_a_time_never_is() {
    let minutes = |count: i64| count * 60;
    let settings = Settings::from(serde_json::json!({}));
    assert!(
        !Session::overdue("idle", 0, minutes(30), &settings),
        "the limit itself is not past it"
    );
    assert!(Session::overdue("idle", 0, minutes(30) + 1, &settings));
    assert!(!Session::overdue("starting", 0, minutes(10), &settings));
    assert!(Session::overdue("starting", 0, minutes(10) + 1, &settings));
    for waits_long in ["working", "waits_for_approval", "ended", "unheard-of"] {
        assert!(
            !Session::overdue(waits_long, 0, minutes(60 * 24), &settings),
            "{waits_long}"
        );
    }
}
