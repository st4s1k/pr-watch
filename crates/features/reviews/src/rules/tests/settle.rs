use prw_pr::debate::UNREAD;
use prw_pr::items::SAID;
use prw_store::decision::Change;

use super::*;

fn snap() -> VerdictSnap {
    VerdictSnap {
        key: "orders#1".into(),
        id: "orders-1-f1".into(),
        row_found: true,
        row_version: 2,
        row_state: "asked".into(),
        row_word: "Asked".into(),
        row_said: String::new(),
        state_word: "In review".into(),
        kept_job: "review-s1".into(),
        session: "s1".into(),
        item_owners: vec!["orders#1".into()],
        heard_before: [Vec::new(), Vec::new()],
    }
}

#[test]
fn settle_verdicts_and_repeat_detection() {
    let agreed = SettleRule::decide_verdict(&snap(), "agreed", &["fixed null check"]).unwrap();
    assert_eq!(agreed.said, "agreed: fixed null check");
    assert!(!agreed.ended_wrong);
    assert_eq!(agreed.decision.actions, Vec::new());
    assert!(matches!(
        &agreed.decision.changes[0],
        Change::Clear { kind: UNREAD, key } if key == "orders#1/orders-1-f1"
    ));
    assert!(matches!(
        &agreed.decision.changes[1],
        Change::MoveSession(mv, session) if mv.event == "agree" && mv.read == 2 && session == "s1"
    ));
    assert_eq!(
        agreed.decision.changes[2],
        Change::NoteText {
            kind: SAID,
            key: "orders#1/orders-1-f1".into(),
            value: "fixed null check".into(),
        }
    );

    let first_round =
        SettleRule::decide_verdict(&snap(), "round", &["missing test", "covered in main"]).unwrap();
    assert_eq!(first_round.said, "debating");
    assert!(first_round
        .decision
        .changes
        .iter()
        .any(|c| matches!(c, Change::MoveSession(mv, _) if mv.event == "debate")));

    let mut second_snap = snap();
    second_snap.heard_before = [vec!["missing test".into()], vec!["different".into()]];
    let repeat_round =
        SettleRule::decide_verdict(&second_snap, "round", &["Missing test!", "another reply"])
            .unwrap();
    assert!(repeat_round
        .said
        .contains("your call (a position repeated)"));
    assert!(repeat_round
        .decision
        .changes
        .iter()
        .any(|c| matches!(c, Change::MoveSession(mv, _) if mv.event == "your_call")));

    assert!(SettleRule::decide_verdict(&snap(), "bogus", &["x"]).is_err());
    assert!(SettleRule::decide_verdict(&snap(), "agreed", &[""]).is_err());
}

#[test]
fn round_on_debating_with_empty_kept_job_succeeds_without_move() {
    let debating = VerdictSnap {
        row_state: "debating".into(),
        kept_job: String::new(),
        ..snap()
    };
    let outcome =
        SettleRule::decide_verdict(&debating, "round", &["missing guard", "handled above"])
            .unwrap();
    assert_eq!(outcome.said, "debating");
    assert_eq!(outcome.decision.actions, Vec::new());
    assert!(!outcome
        .decision
        .changes
        .iter()
        .any(|c| matches!(c, Change::Move(_) | Change::MoveSession(_, _))));
}

#[test]
fn a_verdict_goes_only_to_a_finding_still_waiting_on_one() {
    for waiting in ["open", "asked", "debating"] {
        let snap = VerdictSnap {
            row_state: waiting.into(),
            ..snap()
        };
        assert!(SettleRule::check_waiting(&snap).is_ok(), "{waiting}");
    }
    for settled in ["your_call", "agreed", "done"] {
        let snap = VerdictSnap {
            row_state: settled.into(),
            ..snap()
        };
        assert!(SettleRule::check_waiting(&snap).is_err(), "{settled}");
    }
    let missing = VerdictSnap {
        row_found: false,
        ..snap()
    };
    assert!(SettleRule::check_waiting(&missing).is_err());
}

#[test]
fn each_closing_verdict_moves_the_finding_its_own_way() {
    let moved = |word: &str| {
        let outcome = SettleRule::decide_verdict(&snap(), word, &["in a few words"]).unwrap();
        let event = outcome
            .decision
            .changes
            .iter()
            .find_map(|change| {
                if let Change::MoveSession(mv, _) = change {
                    Some(mv.event)
                } else {
                    None
                }
            })
            .unwrap();
        (event, outcome.ended_wrong)
    };
    assert_eq!(moved("agreed"), (ItemEvent::Agree.word(), false));
    assert_eq!(
        moved("not a problem"),
        (ItemEvent::NotRelevant.word(), true)
    );
    assert_eq!(moved("left as is"), (ItemEvent::Leave.word(), true));
}
