use mockall::predicate::eq;
use serde_json::json;

use super::*;
use crate::MockTracker;

fn tracker() -> MockTracker {
    let mut tracker = MockTracker::new();
    tracker
        .expect_story()
        .returning(|_, _| Ok(json!({"fields": {"status": {"name": "To Do"}}})));
    tracker.expect_transitions().returning(|_| {
        Ok(json!({"transitions": [{"id": "31", "name": "Start", "to": {"name": "In Progress"}}]}))
    });
    tracker
}

#[test]
fn a_move_sends_its_transition_id_once_and_listing_sends_none() {
    let listing = tracker();
    let listed = Transition {
        tracker: &listing,
        key: "PRJ-1",
    }
    .moves(None)
    .unwrap();
    assert_eq!(listed, "PRJ-1 status: To Do\n  31: Start -> In Progress\n");
    let mut moving = tracker();
    moving
        .expect_move_to()
        .with(eq("PRJ-1"), eq("31"))
        .times(1)
        .returning(|_, _| Ok(()));
    let moved = Transition {
        tracker: &moving,
        key: "PRJ-1",
    }
    .moves(Some("31"))
    .unwrap();
    assert!(moved.starts_with("applied 204\n"), "{moved}");
}
