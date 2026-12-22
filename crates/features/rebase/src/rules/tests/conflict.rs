use prw_core::session::Kind;
use prw_pr::engine::{Answer, CONFLICT_UNMERGED};
use prw_pr::readat::ReadAt;
use prw_store::decision::Change;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::rebase::Ran;
use crate::rules::conflict::ConflictRule;
use crate::rules::rebase::START_KEPT;

#[test]
fn check_job_and_brief_enforce_solving_state() {
    assert!(ConflictRule::check_job("orders#1", false, "job".into(), "Fixing").is_err());
    assert_eq!(
        ConflictRule::check_job(
            "orders#1",
            true,
            "orders-1-conflict".into(),
            "Conflicts with main"
        )
        .unwrap(),
        "orders-1-conflict"
    );

    let key: PrKey = "orders#12".parse().unwrap();
    let text = ConflictRule::brief(&key, "main", &["src/a.rs".into(), "src/b.rs".into()]);
    assert!(text.contains("src/a.rs, src/b.rs"));
    assert!(text.contains("ticket-workflow conflicts-solved orders 12"));
    assert!(text.contains("ticket-workflow conflicts-call orders 12"));
}

#[test]
fn unmerged_pins_head_and_call_clears_start() {
    let files = vec!["src/lib.rs".into()];
    let read = ReadAt::of("deadbee".parse().ok(), 1, files.as_slice()).unwrap();
    let decision = ConflictRule::unmerged_decision(&read, "orders#12");
    let decision_twice = ConflictRule::unmerged_decision(&read, "orders#12");
    assert_eq!(decision.changes, decision_twice.changes);
    assert_eq!(
        decision.changes,
        vec![Change::Note {
            kind: CONFLICT_UNMERGED,
            key: "orders#12".into(),
            value: json!({"head": "deadbee", "files": ["src/lib.rs"]}),
        }]
    );

    let call = ConflictRule::decide_call("orders#12");
    assert_eq!(
        call.changes,
        vec![Change::Clear {
            kind: START_KEPT,
            key: "orders#12".into(),
        }]
    );
}

#[test]
fn solved_messages_and_make_way_rules() {
    assert!(ConflictRule::solved_message(
        &Ran::Done(Answer::new("orders#12", "solved"), "solved"),
        "123456789"
    )
    .starts_with("pushed 1234567: your job is done"));
    for (said, reason) in [
        ("base moved", "the base moved while the conflict was solved"),
        (
            "no start head",
            "this rebase began before PR Watch kept its start head",
        ),
        ("pushed meanwhile", "someone pushed to the branch meanwhile"),
    ] {
        assert_eq!(
            ConflictRule::solved_message(
                &Ran::Done(Answer::new("orders#12", said), said),
                "123456789"
            ),
            format!("not pushed: {reason}; PR Watch looks again at its next check\n")
        );
    }
    assert!(
        ConflictRule::solved_message(&Ran::Skipped("late".into()), "123456789")
            .contains("not pushed: late")
    );

    assert!(ConflictRule::can_make_way(
        Some(Kind::Fix),
        Some(Kind::Conflict),
        true
    ));
    assert!(!ConflictRule::can_make_way(
        Some(Kind::Fix),
        Some(Kind::Fix),
        true
    ));
    assert!(!ConflictRule::can_make_way(
        Some(Kind::Review),
        Some(Kind::Conflict),
        true
    ));
}
