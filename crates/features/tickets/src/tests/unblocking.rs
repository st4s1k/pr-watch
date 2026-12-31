use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::notifier::MockNotifier;
use prw_pr::pictureshelf::PictureShelf;
use prw_store::store::{self, Db};
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Unblocking;
use crate::runparts::RunParts;
use crate::ticketrun::TicketRun;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(name: &str) -> (StateDir, Db) {
    let dir = fresh_dir(&format!(
        "prw-unblocking-{}-{name}",
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

fn data(status: &str, flagged: bool, blocker_done: bool, blocker_status: &str) -> Value {
    json!({"rows": [{
        "key": "PRJ-1", "title": "Orders", "url": "https://x.test/browse/PRJ-1",
        "status": status, "category": "indeterminate", "mine": true, "flagged": flagged,
        "blockedBy": [],
        "blockerLinks": [{"key": "PRJ-9", "word": "blocked by", "status": blocker_status,
            "url": "https://x.test/browse/PRJ-9", "done": blocker_done}],
    }]})
}

fn follow(
    state_dir: &StateDir,
    conn: &mut Db,
    notifier: &MockNotifier,
    data: &Value,
) -> Vec<String> {
    let parts = RunParts::new();
    let run = TicketRun {
        notifier,
        ..parts.run(state_dir, None)
    };
    Unblocking { run: &run, data }.follow_on(conn, &PictureShelf::new())
}

#[test]
fn a_cleared_blocker_notifies_once_across_polls() {
    let (state_dir, mut conn) = world("once");
    let mut notifier = MockNotifier::new();
    notifier
        .expect_send()
        .withf(|_, notice| notice.message.contains("PRJ-1") && notice.message.contains("PRJ-9"))
        .times(1)
        .return_const(());
    let held = data("Blocked", true, true, "Done");
    assert_eq!(follow(&state_dir, &mut conn, &notifier, &held).len(), 1);
    assert!(follow(&state_dir, &mut conn, &notifier, &held).is_empty());
    assert_eq!(
        Unblocking::seen(&conn).unblocked("PRJ-1"),
        Some("blocker PRJ-9 is done")
    );
}

#[test]
fn a_blocker_in_a_tester_status_counts_as_cleared() {
    let (state_dir, mut conn) = world("delivered");
    let mut notifier = MockNotifier::new();
    notifier.expect_send().times(1).return_const(());
    let held = data("Blocked", true, false, "Verified on Dev");
    assert_eq!(follow(&state_dir, &mut conn, &notifier, &held).len(), 1);
}

#[test]
fn a_still_open_blocker_stays_quiet() {
    let (state_dir, mut conn) = world("open");
    let mut notifier = MockNotifier::new();
    notifier.expect_send().never();
    let held = data("Blocked", true, false, "In Progress");
    assert!(follow(&state_dir, &mut conn, &notifier, &held).is_empty());
}

#[test]
fn a_hold_cleared_in_jira_notifies_once() {
    let (state_dir, mut conn) = world("manual");
    let mut notifier = MockNotifier::new();
    notifier.expect_send().times(1).return_const(());
    let held = data("Blocked", true, false, "In Progress");
    assert!(follow(&state_dir, &mut conn, &notifier, &held).is_empty());
    let free = json!({"rows": [{
        "key": "PRJ-1", "title": "Orders", "url": "https://x.test/browse/PRJ-1",
        "status": "To Do", "category": "new", "mine": true, "flagged": false,
        "blockedBy": [], "blockerLinks": [],
    }]});
    assert_eq!(follow(&state_dir, &mut conn, &notifier, &free).len(), 1);
    assert!(follow(&state_dir, &mut conn, &notifier, &free).is_empty());
}
