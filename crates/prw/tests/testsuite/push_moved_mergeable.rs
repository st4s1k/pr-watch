//! A rebase's push ends the conflict GitHub reported for the old head: the kept picture says so, and a review pass is
//! told "mergeable: unknown" until the next check reads GitHub. Any other push leaves what the last check read.
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{keep, store};
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_push::lease;
use prw_reviews::standing;
use testkit::Sandbox;

use crate::common::PRW;

const KEY: &str = "orders#196";

/// The `mergeable:` line of a PR that GitHub read in conflict at head `old`, after PR Watch pushed head `new`.
fn mergeable_after_push(level: bool) -> String {
    let s = Sandbox::new(PRW);
    let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
    let before = Picture {
        head: "old".into(),
        conflicts: true,
        merge_state: "DIRTY".into(),
        ..Picture::default()
    };
    keep::put_picture(
        &mut conn,
        PR,
        KEY,
        0,
        &serde_json::to_string(&before).unwrap(),
    )
    .unwrap();
    let reg = Registry::default();
    let state_dir = StateDir::new(s.state());
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 0,
        auto_fix: true,
        auto_push: true,
        auto_merge: false,
    };
    lease::moved(&mut ctx, KEY, "new", level).unwrap();
    let kept = keep::picture(&conn, PR, KEY).unwrap().unwrap();
    let after: Picture = serde_json::from_str(&kept).unwrap();
    assert_eq!(after.head, "new");
    standing::lines(&after)
}

#[test]
fn a_rebases_push_leaves_mergeable_unknown() {
    assert!(mergeable_after_push(true).starts_with("mergeable: unknown\n"));
}

#[test]
fn a_push_that_is_no_rebase_keeps_the_conflict_the_check_read() {
    assert!(mergeable_after_push(false).starts_with("mergeable: conflicts with its base\n"));
}
