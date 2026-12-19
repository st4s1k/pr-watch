use prw_store::decision::Change;

use super::*;

fn base_turn() -> FixTurnSnap {
    FixTurnSnap {
        key: "orders#167".into(),
        job: "fix-orders#167-1".into(),
        auto_fix: true,
        logs: TurnLogs {
            off: false,
            blocked: false,
        },
        worker: None,
        claimed_by: None,
        held_claim: None,
        holder_waiting: None,
        silent: false,
        started: 0,
        hands_over: false,
        taken_at: None,
        held_since: 100,
    }
}

fn base_void() -> VoidSnap {
    VoidSnap {
        key: "orders#167".into(),
        job: "fix-orders#167-1".into(),
        guards: VoidGuards {
            held: false,
            fix_session_lives: false,
        },
        has_staged: false,
        has_due_reply: false,
        unanswered_non_call_threads: vec!["t-1".into()],
        written_replies: vec![VoidReplySnap { id: 1, version: 2 }],
        fixed_locally_items: vec![VoidItemSnap {
            id: "f1".into(),
            version: 3,
        }],
    }
}

#[test]
fn decide_turn_handles_auto_fix_off_blocks_silent_take_and_reruns() {
    let mut off = base_turn();
    off.auto_fix = false;
    let first = ActRule::decide_turn(&off);
    assert_eq!(first.changes.len(), 1);
    assert!(matches!(first.actions.as_slice(), [TurnAction::Log(_)]));

    off.logs.off = true;
    let second = ActRule::decide_turn(&off);
    assert_eq!(second.changes, Vec::new());
    assert_eq!(second.actions, vec![TurnAction::Nothing]);

    let mut held = base_turn();
    held.held_claim = Some("by hand".into());
    held.silent = true;
    held.holder_waiting = Some(false);
    let takes = ActRule::decide_turn(&held);
    assert_eq!(
        takes.actions,
        vec![TurnAction::TakeHeld, TurnAction::StartOrAsk]
    );

    held.taken_at = Some(100);
    let taken_again = ActRule::decide_turn(&held);
    assert_eq!(taken_again.actions, vec![TurnAction::StartOrAsk]);

    let hand_over = FixTurnSnap {
        hands_over: true,
        ..base_turn()
    };
    assert_eq!(
        ActRule::decide_turn(&hand_over).actions,
        vec![TurnAction::TryHandOver, TurnAction::StartOrAsk]
    );

    let claimed_hand_over = FixTurnSnap {
        claimed_by: Some("other".into()),
        hands_over: true,
        ..base_turn()
    };
    assert_eq!(
        ActRule::decide_turn(&claimed_hand_over).actions,
        vec![TurnAction::Log(
            "orders#167: claimed by other: the open work waits for other".into()
        )]
    );
}

#[test]
fn start_or_ask_and_failed_start_respect_limits_and_idempotency() {
    assert_eq!(
        ActRule::decide_start_or_ask(1, false, "ended"),
        StartOrAskDecision::Start { next_count: 2 }
    );
    assert_eq!(
        ActRule::decide_start_or_ask(1, true, "ended"),
        StartOrAskDecision::MoveYourCall("2 ended".into())
    );
    assert_eq!(
        ActRule::decide_failed_start("job", 1, "boom").actions,
        Vec::<String>::new()
    );
    let maxed = ActRule::decide_failed_start("job", 2, "boom");
    assert_eq!(maxed.actions.len(), 1);
    assert!(matches!(maxed.changes.as_slice(), [Change::Clear { .. }]));
}

#[test]
fn void_unpushed_guards_when_held_staged_live_or_due_reply() {
    let decision = ActRule::decide_void_unpushed(&base_void());
    assert_eq!(decision.changes.len(), 4);

    for guard in [
        VoidSnap {
            guards: VoidGuards {
                held: true,
                fix_session_lives: false,
            },
            ..base_void()
        },
        VoidSnap {
            guards: VoidGuards {
                held: false,
                fix_session_lives: true,
            },
            ..base_void()
        },
        VoidSnap {
            has_staged: true,
            ..base_void()
        },
        VoidSnap {
            has_due_reply: true,
            ..base_void()
        },
    ] {
        assert_eq!(ActRule::decide_void_unpushed(&guard).changes, Vec::new());
    }
}

#[test]
fn stalled_rules_release_ended_sessions_and_ignore_other_reasons() {
    let ended = NetStopSnap {
        id: "fix-1".into(),
        pr_key: "orders#167".into(),
        pr_state: Some(Pr::YourCall),
        pr_version: 5,
        pr_why: NET_WAITS_WHY.into(),
        note: NetNote::Waits,
        pr_runs: false,
        session: StopSessionSnap {
            state: SessionState::Ended,
            hears: true,
            tell_stopped: false,
        },
        cli_name: "claude".into(),
    };
    let released = StalledRule::decide_net_stop(&ended, "back_to_fixing", "ask");
    assert_eq!(released.changes.len(), 1);
    assert_eq!(released.actions, vec![StalledAction::ClearNetNote]);

    let other_why = NetStopSnap {
        pr_why: "another reason".into(),
        ..ended
    };
    let kept = StalledRule::decide_net_stop(&other_why, "back_to_fixing", "ask");
    assert_eq!(kept.changes, Vec::new());
    assert_eq!(kept.actions, vec![StalledAction::ClearNetNote]);

    let non_fix_own = OwnStopSnap {
        id: "rev-1".into(),
        pr_key: "orders#167".into(),
        pr_state: Some(Pr::YourCall),
        pr_version: 5,
        pr_why: OWN_WAITS_WHY.into(),
        pr_runs: false,
        parsed: Some(OwnStopParsed {
            is_back: false,
            is_waits: true,
            tried: None,
            word: "fix".into(),
        }),
        is_fix_session: false,
        session: StopSessionSnap {
            state: SessionState::Ended,
            hears: true,
            tell_stopped: false,
        },
        now: 1000,
    };
    let non_fix = StalledRule::decide_own_stop(&non_fix_own, "back_to_fixing", "ask", 60);
    assert_eq!(non_fix.changes, Vec::new());
    assert_eq!(non_fix.actions, vec![StalledAction::ClearOwnNote]);
}
