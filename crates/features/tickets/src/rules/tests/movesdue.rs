use super::*;

fn row(
    key: &'static str,
    step: Option<Step>,
    story: Option<&'static str>,
    status: &'static str,
) -> MoveRow<'static> {
    MoveRow {
        key,
        owes: true,
        step,
        finished: true,
        story,
        hand: DoneHand::default(),
        status,
    }
}

#[test]
fn done_subtask_is_due_only_when_last_by_hand_or_at_standin_target() {
    let mut rows = vec![
        row("PRJ-1", Some(Step::Done), Some("PRJ-9"), "Pending"),
        row("PRJ-2", Some(Step::Done), Some("PRJ-9"), "Ready to Test"),
    ];
    let due = DuePlan {
        rows: &rows,
        target: Some("Ready to Test"),
    }
    .due();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].key, "PRJ-2");
    assert!(due[0].done.last);
    assert!(due[0].done.standin);
    assert!(due[0].keeps_owed(&Owed {
        issue: "PRJ-9".into(),
        point: "story",
        words: ""
    }));
    assert!(due[0].keeps_owed(&Owed {
        issue: "PRJ-2".into(),
        point: "merge",
        words: ""
    }));
    assert!(!due[0].keeps_owed(&Owed {
        issue: "PRJ-2".into(),
        point: "hand",
        words: ""
    }));

    rows[0].hand.left = true;
    let due = DuePlan {
        rows: &rows,
        target: Some("Ready to Test"),
    }
    .due();
    assert_eq!(due.len(), 2);
}

#[test]
fn carry_check_requires_story_opt_in_and_left_by_hand() {
    assert!(CarryCheck {
        has_story: true,
        subtask_is_row: false,
        has_left_by_hand: true
    }
    .carries());
    assert!(!CarryCheck {
        has_story: false,
        subtask_is_row: false,
        has_left_by_hand: true
    }
    .carries());
    assert!(!CarryCheck {
        has_story: true,
        subtask_is_row: true,
        has_left_by_hand: true
    }
    .carries());
    assert!(!CarryCheck {
        has_story: true,
        subtask_is_row: false,
        has_left_by_hand: false
    }
    .carries());
}

#[test]
fn left_check_clears_when_closed_or_done_and_keeps_hand_status_otherwise() {
    assert_eq!(
        LeftCheck {
            closed: true,
            done_in_jira: false,
            hand_at: Some("Pending"),
            jira_status: "In Review"
        }
        .decide(),
        LeftAction::Clear
    );
    assert_eq!(
        LeftCheck {
            closed: false,
            done_in_jira: true,
            hand_at: None,
            jira_status: "Closed"
        }
        .decide(),
        LeftAction::Clear
    );
    assert_eq!(
        LeftCheck {
            closed: false,
            done_in_jira: false,
            hand_at: Some("Pending"),
            jira_status: "In Review"
        }
        .decide(),
        LeftAction::Keep("Pending".into())
    );
    assert_eq!(
        LeftCheck {
            closed: false,
            done_in_jira: false,
            hand_at: None,
            jira_status: "In Review"
        }
        .decide(),
        LeftAction::Keep("In Review".into())
    );
}

#[test]
fn decline_moves_on_at_your_call_when_one_owed_and_records_declined_otherwise() {
    let flag = json!({"issue": "PRJ-2", "column": "merged", "step": "your_call", "state": "stuck", "point": "hand"});
    assert!(DeclineCheck::asked_flag(&flag, "hand"));
    assert!(!DeclineCheck::asked_flag(&flag, "pr"));
    assert_eq!(
        DeclineCheck {
            step: Some(Step::YourCall),
            owes_one: true,
            point: "hand",
            flag: &flag
        }
        .decide(),
        DeclineAction::NotNow
    );
    assert_eq!(
        DeclineCheck {
            step: Some(Step::MovingJira),
            owes_one: false,
            point: "hand",
            flag: &flag
        }
        .decide(),
        DeclineAction::MarkDeclined(
            json!({"column": "merged", "step": "your_call", "state": "declined", "declined": ["PRJ-2:hand"]})
        )
    );
}

#[test]
fn answer_outcome_maps_moved_stuck_and_failed_responses() {
    let flag = json!({"column": "merged", "step": "moving_jira", "declined": ["PRJ-1:start"]});
    let check = AnswerCheck {
        flag: &flag,
        from_status: "Blocked",
        target: "Pending",
        carry: true,
    };
    assert_eq!(
        check.decide(&Ok("Moved to Pending".into())),
        AnswerOutcome::Moved {
            clear_left: true,
            kept: Some(
                json!({"column": "merged", "step": "moving_jira", "state": "declined", "declined": ["PRJ-1:start"]})
            ),
            reply: String::new(),
        }
    );
    let stuck = check.decide(&Ok("Jira has no way to Pending".into()));
    assert!(
        matches!(stuck, AnswerOutcome::Stuck(v) if v["state"] == "stuck" && v["from"] == "Blocked")
    );
    let failed = check.decide(&Err(Fail::Failed {
        status: Some(500),
        line: "boom".into(),
    }));
    assert!(
        matches!(failed, AnswerOutcome::Failed(msg) if msg.starts_with("Move to Pending failed:"))
    );
}

#[test]
fn move_line_exposes_ask_only_for_asked_or_your_call_stuck_in_matching_column() {
    let asked = json!({"column": Column::PrOpened.word(), "state": "asked", "point": "pr", "said": "its PR opened. Move it to Pending?"});
    let line = MoveLine::of(&asked, Some(Step::Pr)).unwrap();
    assert_eq!(line["ask"]["point"], "pr");
    assert!(MoveLine::of(&asked, Some(Step::Done)).is_none());
    let stuck = json!({"column": Column::Merged.word(), "state": "stuck", "point": "hand", "said": "Jira has no way\nfrom Blocked"});
    let line = MoveLine::of(&stuck, Some(Step::YourCall)).unwrap();
    assert_eq!(line["ask"]["point"], "hand");
    assert_eq!(line["stuck"], true);
}

#[test]
fn needs_left_by_hand_only_when_done_owed_and_finished() {
    assert!(DuePlan::needs_left_by_hand(Some(Step::Done), true, true));
    assert!(!DuePlan::needs_left_by_hand(Some(Step::Build), true, true));
    assert!(!DuePlan::needs_left_by_hand(Some(Step::Done), false, true));
    assert!(!DuePlan::needs_left_by_hand(Some(Step::Done), true, false));
}

#[test]
fn done_ticket_with_steps_pressed_is_due_and_keeps_its_own_merge_and_story_moves() {
    let mut subtask = row("ABC-13", Some(Step::Done), Some("ABC-12"), "Pending");
    subtask.hand.pressed = true;
    let mut lone = row("ABC-20", Some(Step::Done), None, "Pending");
    lone.hand.pressed = true;
    let due = DuePlan {
        rows: &[subtask, lone],
        target: Some("Ready to Test"),
    }
    .due();
    assert_eq!(due.len(), 2);
    assert!(due[0].keeps_owed(&Owed {
        issue: "ABC-13".into(),
        point: "merge",
        words: ""
    }));
    assert!(due[0].keeps_owed(&Owed {
        issue: "ABC-12".into(),
        point: "story",
        words: ""
    }));
    assert!(!due[0].keeps_owed(&Owed {
        issue: "ABC-13".into(),
        point: "hand",
        words: ""
    }));
    assert!(due[1].keeps_owed(&Owed {
        issue: "ABC-20".into(),
        point: "story",
        words: ""
    }));
    assert!(!due[1].keeps_owed(&Owed {
        issue: "ABC-20".into(),
        point: "hand",
        words: ""
    }));
}

#[test]
fn a_done_ticket_keeps_another_tickets_move_only_the_story_move_when_it_is_the_last() {
    let due = |last: bool| Due {
        key: "ABC-13",
        step: Some(Step::Done),
        column: Column::Merged,
        owes: true,
        done: DoneDue {
            last,
            pressed: false,
            standin: false,
        },
    };
    let owed = |issue: &str, point: &'static str| Owed {
        issue: issue.into(),
        point,
        words: "Its PR merged",
    };
    assert!(due(true).keeps_owed(&owed("ABC-12", "story")));
    assert!(!due(true).keeps_owed(&owed("ABC-12", "merge")));
    assert!(!due(false).keeps_owed(&owed("ABC-12", "story")));
    assert!(!due(true).keeps_owed(&owed("ABC-13", "story")));
}

#[test]
fn a_step_moves_in_its_own_jira_column_and_not_yours_in_the_merged_one() {
    assert_eq!(DuePlan::column_of(Step::Pr), Some(Column::PrOpened));
    assert_eq!(DuePlan::column_of(Step::NotYours), Some(Column::Merged));
    assert_eq!(DuePlan::column_of(Step::Waits), None);
}

#[test]
fn a_ticket_at_its_pr_is_due_in_the_pr_column_only_while_it_owes_a_move() {
    let mut owing = row("ABC-13", Some(Step::Pr), Some("ABC-12"), "In Review");
    let plan = |rows: &[MoveRow<'static>]| {
        DuePlan { rows, target: None }
            .due()
            .iter()
            .map(|due| (due.key, due.column))
            .collect::<Vec<_>>()
    };
    assert_eq!(plan(&[owing]), vec![("ABC-13", Column::PrOpened)]);
    owing.owes = false;
    assert_eq!(plan(&[owing]), Vec::new());
}
