use prw_core::state::table_of;

use super::*;

#[test]
fn press_rules_cover_switches_unsaved_moves_and_send_gates() {
    let table = table_of::<Pr>();
    assert!(PressRule::check_pr(false, 1, "o#1".into(), "t".into(), true, true).is_err());
    assert!(PressRule::decide_switch(false, true, "t").is_err());
    assert!(PressRule::decide_switch(true, true, "t").is_ok());

    assert_eq!(
        PressRule::decide_unsaved_press(CheckoutPress::Keep, None, "t"),
        UnsavedPressAction::StartSession
    );
    assert!(matches!(
        PressRule::decide_unsaved_press(CheckoutPress::Throw, Some("held"), "t"),
        UnsavedPressAction::FinishThrow { held: Some(_), .. }
    ));

    let (moved, rebase) = PressRule::decide_sent_on(
        &SentOnSnap {
            key: "o#1".into(),
            pr_state: Pr::YourCall,
            pr_version: 3,
            pr_why: format!("{REBASE_STOPPED}: {UNSAVED}"),
        },
        &table,
    )
    .unwrap();
    assert!(rebase);
    let [Change::Move(sent_on)] = &moved.changes[..] else {
        panic!("{:?}", moved.changes);
    };
    assert_eq!(sent_on.why, "Leftover files set aside");

    let gate = SendPlanSnap {
        toast: "orders #1".into(),
        open: SendOpenSnap {
            picture_readable: true,
            items_readable: true,
            empty: false,
        },
        holder_id: Some("s1".into()),
        waiting_on: "main".into(),
        telling_stopped: true,
    };
    let err = PressRule::decide_send_gate(&gate).unwrap_err();
    assert_eq!(err.kind, SendRefusal::Stopped);
    assert!(err.kind.passes());
    assert!(!SendRefusal::NothingOpen.passes() && !SendRefusal::PrGone.passes());
    assert!(err.said.1.contains("you stopped telling"), "{}", err.said.1);

    assert!(PressRule::decide_card_switch(CardSwitchSnap {
        exists_and_mine: true,
        pr: "orders#1".parse().unwrap(),
        switch: SwitchKind::parse(prw_pr::autofix::SWITCH),
        on: true,
    })
    .is_some());
    assert!(SwitchKind::parse("unknown").is_none());
}

#[test]
fn a_send_over_an_unread_pr_says_what_cannot_be_read_and_what_comes_next() {
    let unread = |picture_readable, items_readable| {
        PressRule::decide_send_gate(&SendPlanSnap {
            toast: "orders #1".into(),
            open: SendOpenSnap {
                picture_readable,
                items_readable,
                empty: true,
            },
            holder_id: Some("s1".into()),
            waiting_on: "main".into(),
            telling_stopped: false,
        })
        .unwrap_err()
    };

    let facts = unread(false, false);
    let findings = unread(true, false);

    assert_eq!(facts.kind, SendRefusal::Unreadable);
    assert_eq!(
        facts.said,
        (
            false,
            "orders #1: PR Watch cannot read what it stored about this PR; the next check reads it again".into()
        )
    );
    assert_eq!(findings.kind, SendRefusal::Unreadable);
    assert_eq!(
        findings.said,
        (
            false,
            "orders #1: PR Watch cannot read this PR's findings now; press again in a moment"
                .into()
        )
    );
}
