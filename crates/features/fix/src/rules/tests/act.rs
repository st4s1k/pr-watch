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

#[test]
fn the_fix_session_is_not_told_while_a_loud_hold_keeps_its_pr() {
    assert!(!ActRule::should_tell_holder(true, false, true));
    assert!(ActRule::should_tell_holder(false, false, true));
    assert!(ActRule::should_tell_holder(true, true, true));
    assert!(ActRule::should_tell_holder(true, false, false));
}

#[test]
fn a_network_note_reads_its_word() {
    assert_eq!(NetNote::parse("back"), NetNote::Back);
    assert_eq!(NetNote::parse("due"), NetNote::Due);
    assert_eq!(NetNote::parse("waits"), NetNote::Waits);
    assert_eq!(NetNote::parse("told"), NetNote::Other);
}

#[test]
fn a_hold_is_taken_only_when_it_is_silent_and_its_holder_no_longer_waits() {
    let left_alone = TurnAction::Log("orders#167: left alone: by hand".into());
    let mut still_waiting = base_turn();
    still_waiting.held_claim = Some("by hand".into());
    still_waiting.silent = true;
    still_waiting.holder_waiting = Some(true);
    assert_eq!(
        ActRule::decide_turn(&still_waiting).actions,
        vec![left_alone.clone()]
    );

    let mut loud = base_turn();
    loud.held_claim = Some("by hand".into());
    loud.silent = false;
    loud.holder_waiting = Some(false);
    assert_eq!(ActRule::decide_turn(&loud).actions, vec![left_alone]);
}

#[test]
fn a_hand_over_is_tried_only_before_the_second_start() {
    let mut first = base_turn();
    first.hands_over = true;
    first.started = 1;
    assert_eq!(
        ActRule::decide_turn(&first).actions,
        vec![TurnAction::TryHandOver, TurnAction::StartOrAsk]
    );
    first.started = STARTS;
    assert_eq!(
        ActRule::decide_turn(&first).actions,
        vec![TurnAction::StartOrAsk]
    );
}

#[test]
fn a_silent_hold_taken_before_this_hold_began_is_taken_again() {
    let mut held = base_turn();
    held.held_claim = Some("by hand".into());
    held.silent = true;
    held.holder_waiting = Some(false);
    held.taken_at = Some(50);
    assert_eq!(
        ActRule::decide_turn(&held).actions,
        vec![TurnAction::TakeHeld, TurnAction::StartOrAsk]
    );
}

#[test]
fn a_network_note_is_due_only_in_the_check_that_saw_it() {
    assert!(ActRule::network_note_due(Some(500), 500));
    assert!(!ActRule::network_note_due(Some(400), 500));
    assert!(!ActRule::network_note_due(None, 500));
}

fn net_stop(note: NetNote, state: SessionState, pr_state: Pr, why: &str) -> NetStopSnap {
    NetStopSnap {
        id: "fix-1".into(),
        pr_key: "orders#167".into(),
        pr_state: Some(pr_state),
        pr_version: 5,
        pr_why: why.into(),
        note,
        pr_runs: false,
        session: StopSessionSnap {
            state,
            hears: true,
            tell_stopped: false,
        },
        cli_name: "claude".into(),
    }
}

fn back_to_fixing() -> Change {
    Change::Move(Move {
        tbl: PR,
        key: "orders#167".into(),
        event: "back_to_fixing",
        by: Who::App,
        why: "the session works again".into(),
        job_kind: Some(Kind::Fix.word()),
        read: 5,
    })
}

#[test]
fn a_back_note_moves_the_pr_back_only_while_its_session_is_there() {
    let there = net_stop(
        NetNote::Back,
        SessionState::Idle,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    let back = StalledRule::decide_net_stop(&there, "back_to_fixing", "ask");
    assert_eq!(back.changes, vec![back_to_fixing()]);
    assert_eq!(back.actions, vec![StalledAction::ClearNetNote]);

    let gone = net_stop(
        NetNote::Back,
        SessionState::Missing,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    let cleared = StalledRule::decide_net_stop(&gone, "back_to_fixing", "ask");
    assert_eq!(cleared.changes, Vec::new());
    assert_eq!(cleared.actions, vec![StalledAction::ClearNetNote]);
}

#[test]
fn a_due_network_note_tells_an_idle_session_that_hears_to_go_on() {
    let go_on = StalledAction::SendNetGoOn {
        id: "fix-1".into(),
        cli_name: "claude".into(),
    };
    let idle = net_stop(
        NetNote::Due,
        SessionState::Idle,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    let told = StalledRule::decide_net_stop(&idle, "back_to_fixing", "ask");
    assert_eq!(told.changes, vec![back_to_fixing()]);
    assert_eq!(told.actions, vec![go_on]);

    let working = net_stop(
        NetNote::Due,
        SessionState::Working,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    let mut deaf = net_stop(
        NetNote::Due,
        SessionState::Idle,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    deaf.session.hears = false;
    let mut stopped = net_stop(
        NetNote::Due,
        SessionState::Idle,
        Pr::YourCall,
        NET_WAITS_WHY,
    );
    stopped.session.tell_stopped = true;
    for snap in [working, deaf, stopped] {
        assert_eq!(
            StalledRule::decide_net_stop(&snap, "back_to_fixing", "ask").actions,
            Vec::new()
        );
    }
}

#[test]
fn a_waiting_network_note_asks_you_for_an_idle_fixing_pr_and_marks_a_working_one_told() {
    let idle = net_stop(NetNote::Waits, SessionState::Idle, Pr::Fixing, "");
    let asked = StalledRule::decide_net_stop(&idle, "back_to_fixing", "ask");
    assert_eq!(
        asked.changes,
        vec![Change::Move(Move {
            tbl: PR,
            key: "orders#167".into(),
            event: "ask",
            by: Who::App,
            why: NET_WAITS_WHY.into(),
            job_kind: None,
            read: 5,
        })]
    );
    assert_eq!(
        asked.actions,
        vec![StalledAction::Log(format!("orders#167: {NET_WAITS_WHY}"))]
    );

    let idle_your_call = net_stop(NetNote::Waits, SessionState::Idle, Pr::YourCall, "");
    let stays = StalledRule::decide_net_stop(&idle_your_call, "back_to_fixing", "ask");
    assert_eq!(stays.changes, Vec::new());
    assert_eq!(stays.actions, Vec::new());

    let working = net_stop(NetNote::Waits, SessionState::Working, Pr::Fixing, "");
    let told = StalledRule::decide_net_stop(&working, "back_to_fixing", "ask");
    assert_eq!(told.changes, Vec::new());
    assert_eq!(told.actions, vec![StalledAction::PutNetNote("told")]);

    let other = net_stop(NetNote::Waits, SessionState::Other, Pr::Fixing, "");
    let nothing = StalledRule::decide_net_stop(&other, "back_to_fixing", "ask");
    assert_eq!(nothing.changes, Vec::new());
    assert_eq!(nothing.actions, Vec::new());
}

fn own_stop(pr_state: Pr, why: &str, tried: Option<i64>) -> OwnStopSnap {
    OwnStopSnap {
        id: "fix-1".into(),
        pr_key: "orders#167".into(),
        pr_state: Some(pr_state),
        pr_version: 5,
        pr_why: why.into(),
        pr_runs: false,
        parsed: Some(OwnStopParsed {
            is_back: false,
            is_waits: true,
            tried,
            word: "go on".into(),
        }),
        is_fix_session: true,
        session: StopSessionSnap {
            state: SessionState::Idle,
            hears: true,
            tell_stopped: false,
        },
        now: 1000,
    }
}

#[test]
fn an_idle_fix_session_waiting_on_its_own_fix_is_told_to_go_on_once_its_cooldown_passed() {
    let go_on = vec![StalledAction::SendOwnGoOn {
        id: "fix-1".into(),
        word: "go on".into(),
    }];
    let decide = |snap: &OwnStopSnap| StalledRule::decide_own_stop(snap, "back", "ask", 60);

    assert_eq!(
        decide(&own_stop(Pr::YourCall, OWN_WAITS_WHY, None)).actions,
        go_on
    );
    assert_eq!(
        decide(&own_stop(Pr::YourCall, OWN_WAITS_WHY, Some(940))).actions,
        go_on
    );
    assert_eq!(
        decide(&own_stop(Pr::YourCall, OWN_WAITS_WHY, Some(941))).actions,
        Vec::new()
    );
    assert_eq!(
        decide(&own_stop(Pr::YourCall, "another reason", None)).actions,
        Vec::new()
    );
    assert_eq!(
        decide(&own_stop(Pr::Pushing, OWN_WAITS_WHY, None)).actions,
        Vec::new()
    );

    let mut deaf = own_stop(Pr::YourCall, OWN_WAITS_WHY, None);
    deaf.session.hears = false;
    assert_eq!(decide(&deaf).actions, Vec::new());
    let mut stopped = own_stop(Pr::YourCall, OWN_WAITS_WHY, None);
    stopped.session.tell_stopped = true;
    assert_eq!(decide(&stopped).actions, Vec::new());
}

#[test]
fn a_try_inside_the_cooldown_is_remembered_after_the_pr_goes_back_to_fixing() {
    let back = |tried| {
        let mut snap = own_stop(Pr::YourCall, OWN_WAITS_WHY, tried);
        snap.parsed = Some(OwnStopParsed {
            is_back: true,
            is_waits: false,
            tried,
            word: "settled".into(),
        });
        snap
    };
    let decide = |snap: &OwnStopSnap| StalledRule::decide_own_stop(snap, "back", "ask", 60);
    let to_fixing = vec![Change::Move(Move {
        tbl: PR,
        key: "orders#167".into(),
        event: "back",
        by: Who::App,
        why: "the session works again".into(),
        job_kind: Some(Kind::Fix.word()),
        read: 5,
    })];

    for (tried, note) in [
        (Some(941), StalledAction::SetOwnTold),
        (Some(940), StalledAction::ClearOwnNote),
        (None, StalledAction::ClearOwnNote),
    ] {
        let decision = decide(&back(tried));
        assert_eq!(decision.changes, to_fixing, "tried {tried:?}");
        assert_eq!(decision.actions, vec![note], "tried {tried:?}");
    }

    let mut other_kind = back(Some(941));
    other_kind.is_fix_session = false;
    let decision = decide(&other_kind);
    assert_eq!(decision.changes, Vec::new());
    assert_eq!(decision.actions, vec![StalledAction::ClearOwnNote]);
}
