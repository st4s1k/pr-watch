use super::*;

const KEY: &str = "PRJ-1";
const T0: i64 = 1_762_074_000;

fn owed(point: &'static str) -> Owed {
    Owed {
        issue: KEY.into(),
        point,
        words: "Its PR opened",
    }
}

fn wanted(how: &str) -> Vec<(&'static str, Row)> {
    vec![("pr", (Some("Pending".into()), how.into()))]
}

fn in_progress() -> Standing {
    Standing {
        status: "In Progress".into(),
        category: "indeterminate".into(),
    }
}

fn owing<'a>(
    owed: &'a Owed,
    wanted: &'a [(&'static str, Row)],
    before: Option<&'a Value>,
    at: &'a Standing,
) -> Owing<'a> {
    Owing {
        owed,
        carries: false,
        wanted,
        before,
        at,
        again: false,
        full: false,
        now: T0,
        standin: None,
    }
}

fn read_columns() -> Known {
    Known {
        columns: Fact::Read(None),
        ..Known::default()
    }
}

#[test]
fn a_slot_reads_its_columns_before_anything_else() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    assert_eq!(
        owing(&one, &rows, None, &at)
            .decide(&Known::default())
            .err(),
        Some(Need::Columns)
    );
}

#[test]
fn a_ticket_done_in_jira_asks_jira_for_nothing_more() {
    let closed = Standing {
        status: "Closed".into(),
        category: "done".into(),
    };
    let rows = vec![
        ("merge", (Some("Closed".into()), "auto".to_string())),
        ("story", (Some("Ready to Test".into()), "ask".to_string())),
    ];
    let story = owed("story");
    let turned = owing(&story, &rows, None, &closed).decide(&read_columns());
    assert_eq!(turned.map(|one| one.turn), Ok(Turn::Passed));
    let merge = owed("merge");
    let turned = owing(&merge, &rows, None, &closed).decide(&read_columns());
    assert_eq!(turned.map(|one| one.turn), Ok(Turn::At("Closed".into())));
}

#[test]
fn a_row_at_a_dash_moves_nothing() {
    for point in ["start", "hand"] {
        let (one, at) = (owed(point), in_progress());
        let rows = vec![(point, (None, "auto".to_string()))];
        for full in [false, true] {
            let mut slot = owing(&one, &rows, None, &at);
            slot.full = full;
            let turned = slot.decide(&Known::default());
            assert_eq!(
                turned.map(|one| one.turn),
                Ok(Turn::Passed),
                "{point}, fully automatic {full}"
            );
        }
    }
}

#[test]
fn the_hand_row_moves_to_the_status_you_set() {
    let (one, at) = (owed("hand"), in_progress());
    let rows = vec![("hand", (Some("Ready to Test".into()), "auto".to_string()))];
    assert_eq!(
        owing(&one, &rows, None, &at).decide(&read_columns()).err(),
        Some(Need::Move("Ready to Test".into()))
    );
}

#[test]
fn a_merged_subtask_with_a_part_by_hand_is_asked_to_close_not_moved_to_pending() {
    let (one, at) = (owed("hand"), in_progress());
    let rows = vec![
        ("merge", (Some("Closed".into()), "auto".to_string())),
        ("hand", (Some("Pending".into()), "auto".to_string())),
    ];
    let mut slot = owing(&one, &rows, None, &at);
    slot.carries = true;
    let turned = slot.decide(&read_columns()).unwrap();
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(
        (flag["state"].clone(), flag["target"].clone()),
        (json!("asked"), json!("Closed"))
    );
    assert_eq!(
        flag["said"],
        "Close PRJ-1? Its by-hand checks go to its story's For QA."
    );
    assert_eq!(flag["carry"], true);
    assert_eq!(turned.actions, Vec::new());
}

#[test]
fn a_move_set_to_ask_holds_its_question_and_moves_nothing() {
    let (one, rows, at) = (owed("pr"), wanted("ask"), in_progress());
    let turned = owing(&one, &rows, None, &at)
        .decide(&read_columns())
        .unwrap();
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(flag["state"], "asked");
    assert_eq!(flag["said"], "its PR opened. Move it to Pending?");
    assert_eq!(
        turned.line.as_deref(),
        Some("PRJ-1: asks to move to Pending")
    );
}

#[test]
fn an_automatic_move_asks_for_the_move_then_stands_at_its_status() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let slot = owing(&one, &rows, None, &at);
    assert_eq!(
        slot.decide(&read_columns()).err(),
        Some(Need::Move("Pending".into()))
    );
    let moved = Known {
        moved: Some(Ok("Moved to Pending".into())),
        ..read_columns()
    };
    assert_eq!(
        slot.decide(&moved).unwrap(),
        Turned {
            turn: Turn::At("Pending".into()),
            line: Some("PRJ-1: Moved to Pending".into()),
            actions: Vec::new(),
        }
    );
}

#[test]
fn a_failed_move_is_one_line_in_errors_and_tried_again_at_the_next_check() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let failed = Known {
        moved: Some(Err(Fail::Failed {
            status: None,
            line: "Jira is down".into(),
        })),
        ..read_columns()
    };
    let turned = owing(&one, &rows, None, &at).decide(&failed).unwrap();
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(
        (flag["state"].clone(), flag["error"].clone()),
        (json!("failed"), json!(true))
    );
    assert_eq!(
        turned.actions,
        vec![Action::Report {
            source: source(KEY),
            what: "PRJ-1: its move to Pending in Jira failed".into(),
            detail: "Jira is down".into(),
            hint: Some(AGAIN.into()),
        }]
    );
    assert_eq!(
        owing(&one, &rows, Some(flag), &at)
            .decide(&read_columns())
            .err(),
        Some(Need::Move("Pending".into()))
    );
    let settled = settle(Step::Done, Some(flag), &[]).decide();
    assert!(settled.recovered);
    assert_eq!(settled.flag, None);
}

#[test]
fn a_stuck_slot_asks_jira_for_a_way_only_at_your_call() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let stuck = json!({"issue": KEY, "point": "pr", "state": "stuck", "from": "In Progress", "target": "Pending"});
    let mut slot = owing(&one, &rows, Some(&stuck), &at);
    assert_eq!(
        slot.decide(&read_columns()).map(|one| one.turn),
        Ok(Turn::Holds(stuck.clone()))
    );
    slot.again = true;
    assert_eq!(
        slot.decide(&read_columns()).err(),
        Some(Need::Way("Pending".into()))
    );
    let way = Known {
        way: Some(Ok(true)),
        ..read_columns()
    };
    assert_eq!(slot.decide(&way).map(|one| one.turn), Ok(Turn::Way));
}

fn stuck_flag() -> Value {
    json!({"issue": KEY, "point": "pr", "state": "stuck", "from": "In Progress", "target": "Pending"})
}

#[test]
fn a_stuck_slot_keeps_the_time_jira_said_no_way() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let stuck = stuck_flag();
    let mut slot = owing(&one, &rows, Some(&stuck), &at);
    slot.again = true;
    let no_way = Known {
        way: Some(Ok(false)),
        ..read_columns()
    };
    let mut asked = stuck_flag();
    asked["wayAt"] = json!(T0);
    assert_eq!(
        slot.decide(&no_way).map(|one| one.turn),
        Ok(Turn::Holds(asked))
    );
}

#[test]
fn a_stuck_slot_asks_jira_again_only_15_minutes_after_no_way() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let mut stuck = stuck_flag();
    stuck["wayAt"] = json!(T0);
    let mut slot = owing(&one, &rows, Some(&stuck), &at);
    slot.again = true;
    slot.now = T0 + 15 * 60 - 1;
    assert_eq!(
        slot.decide(&read_columns()).map(|one| one.turn),
        Ok(Turn::Holds(stuck.clone()))
    );
    slot.now = T0 + 15 * 60;
    assert_eq!(
        slot.decide(&read_columns()).err(),
        Some(Need::Way("Pending".into()))
    );
}

#[test]
fn a_failed_way_ask_keeps_the_flag_so_the_next_check_asks_again() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let stuck = stuck_flag();
    let mut slot = owing(&one, &rows, Some(&stuck), &at);
    slot.again = true;
    let failed = Known {
        way: Some(Err(Fail::Failed {
            status: Some(500),
            line: "Jira answered 500".into(),
        })),
        ..read_columns()
    };
    let Ok(Turned {
        turn: Turn::Holds(kept),
        ..
    }) = slot.decide(&failed)
    else {
        panic!("a failed ask holds the flag");
    };
    assert_eq!(kept, stuck);
    let next = owing(&one, &rows, Some(&kept), &at);
    let next = Owing {
        again: true,
        now: T0 + 60,
        ..next
    };
    assert_eq!(
        next.decide(&read_columns()).err(),
        Some(Need::Way("Pending".into()))
    );
}

fn settle<'a>(step: Step, kept: Option<&'a Value>, turns: &'a [(&'a str, Turn)]) -> Settle<'a> {
    Settle {
        step: Some(step),
        column: Column::Merged,
        kept,
        turns,
        carries: false,
    }
}

#[test]
fn a_stuck_move_at_moving_in_jira_goes_to_no_way() {
    let flag = json!({"state": "stuck", "said": "Jira has no way to Closed\nfrom Review"});
    let turns = [("merge", Turn::Holds(flag))];
    let settled = settle(Step::MovingJira, None, &turns).decide();
    assert_eq!(
        settled.next,
        Some((StepEvent::NoWay, "Jira has no way to Closed".into()))
    );
    assert_eq!(settled.flag.unwrap()["column"], "merged");
}

#[test]
fn a_ticket_at_its_status_goes_on_in_jira_and_keeps_its_part_by_hand() {
    let turns = [("hand", Turn::At("Pending".into()))];
    let settled = settle(Step::MovingJira, None, &turns).decide();
    assert_eq!(
        settled,
        Settled {
            flag: None,
            recovered: false,
            left: Some(Left {
                hand_at: Some("Pending".into()),
                closed: false,
            }),
            next: Some((StepEvent::InJira, "Jira is at its status".into())),
        }
    );
}

#[test]
fn a_declined_move_is_kept_when_nothing_else_holds() {
    let kept = json!({"column": "merged", "state": "declined", "declined": ["PRJ-1:merge"]});
    let settled = settle(Step::YourCall, Some(&kept), &[]).decide();
    assert_eq!(
        settled.flag,
        Some(
            json!({"column": "merged", "step": "your_call", "state": "declined", "declined": ["PRJ-1:merge"]})
        )
    );
    assert_eq!(
        settled.next,
        Some((StepEvent::InJira, "Jira is at its status".into()))
    );
}

#[test]
fn a_ticket_already_at_its_target_returns_at_without_asking_jira_to_move() {
    let (one, rows, at) = (
        owed("start"),
        vec![("start", (Some("In Progress".into()), "auto".into()))],
        in_progress(),
    );
    let turned = owing(&one, &rows, None, &at)
        .decide(&read_columns())
        .unwrap();
    assert_eq!(turned.turn, Turn::At("In Progress".into()));
    assert_eq!(turned.line, None);
}

#[test]
fn qa_cannot_closes_subtask_while_qa_note_keeps_merge_target() {
    let rows = vec![("merge", (Some("Ready to Test".into()), "auto".into()))];
    let (one, at) = (owed("merge"), in_progress());
    let mut known = read_columns();
    known.qa = Some(Ok(Qa::Cannot));
    assert_eq!(
        owing(&one, &rows, None, &at).decide(&known).err(),
        Some(Need::Move("Closed".into()))
    );
    known.qa = Some(Ok(Qa::Can));
    assert_eq!(
        owing(&one, &rows, None, &at).decide(&known).err(),
        Some(Need::Move("Ready to Test".into()))
    );
}

#[test]
fn fully_automatic_carries_or_closes_subtask_without_asking() {
    let rows = vec![
        ("merge", (Some("Closed".into()), "auto".into())),
        ("hand", (Some("Pending".into()), "auto".into())),
    ];
    let (one, at) = (owed("hand"), in_progress());
    let mut slot = owing(&one, &rows, None, &at);
    slot.carries = true;
    slot.full = true;
    assert_eq!(
        slot.decide(&read_columns()).err(),
        Some(Need::Move("Closed".into()))
    );
    let merge = owed("merge");
    let mut merge_slot = owing(&merge, &rows, None, &at);
    merge_slot.full = true;
    let mut known = read_columns();
    known.qa = Some(Ok(Qa::Can));
    assert_eq!(
        merge_slot.decide(&known).err(),
        Some(Need::Move("Closed".into()))
    );
}

#[test]
fn your_call_with_way_moves_back_to_moving_jira() {
    let settled = settle(Step::YourCall, None, &[("hand", Turn::Way)]).decide();
    assert_eq!(
        settled.next,
        Some((StepEvent::Way, "Jira offers a way again".into()))
    );
    assert_eq!(settled.flag, None);
}

#[test]
fn declined_slot_is_passed_without_asking() {
    let (one, rows, at) = (owed("pr"), wanted("ask"), in_progress());
    let before = json!({"declined": ["PRJ-1:pr"]});
    let turned = owing(&one, &rows, Some(&before), &at)
        .decide(&Known::default())
        .unwrap();
    assert_eq!(turned.turn, Turn::Passed);
}

#[test]
fn a_turn_ends_the_walk_when_it_holds_is_blocked_or_offers_a_way() {
    assert!(Turn::Holds(json!({})).ends());
    assert!(Turn::Blocked { wait_stands: false }.ends());
    assert!(Turn::Way.ends());
    assert!(!Turn::Passed.ends());
    assert!(!Turn::At("Pending".into()).ends());
}

#[test]
fn a_fact_is_found_only_once_read_with_something_in_it() {
    assert_eq!(Fact::Read(Some(3)).found(), Some(&3));
    assert_eq!(Fact::<u8>::Read(None).found(), None);
    assert_eq!(Fact::<u8>::Unread.found(), None);
}

#[test]
fn an_empty_qa_note_asks_for_the_note_on_the_story_move_only() {
    let at = in_progress();
    let link = "https://jira.test/browse/PRJ-1";
    let story = owed("story");
    let story_rows = vec![("story", (Some("Ready to Test".into()), "auto".into()))];
    let mut known = read_columns();
    known.wait = Fact::Read(None);
    known.qa = Some(Ok(Qa::Empty(link.into())));
    for full in [false, true] {
        let mut slot = owing(&story, &story_rows, None, &at);
        slot.full = full;
        let turned = slot.decide(&known).unwrap();
        let Turn::Holds(asked) = &turned.turn else {
            panic!("{full}: {turned:?}");
        };
        assert_eq!(asked["note"], json!(true), "{full}");
        assert_eq!(asked["url"], json!(link), "{full}");
        assert_eq!(
            turned.line.as_deref(),
            Some("PRJ-1: asks for its QA note"),
            "{full}"
        );
    }

    let merge = owed("merge");
    let merge_rows = vec![("merge", (Some("Ready to Test".into()), "auto".into()))];
    assert_eq!(
        owing(&merge, &merge_rows, None, &at).decide(&known).err(),
        Some(Need::Move("Ready to Test".into()))
    );
}

fn asked_before(point: &str, target: &str, note: bool) -> Value {
    json!({"issue": KEY, "point": point, "state": "asked", "target": target, "note": note, "said": "asked"})
}

#[test]
fn the_ask_for_a_qa_note_is_said_once_while_it_stands_for_the_same_target() {
    let at = in_progress();
    let story = owed("story");
    let rows = vec![("story", (Some("Ready to Test".into()), "auto".into()))];
    let mut known = read_columns();
    known.wait = Fact::Read(None);
    known.qa = Some(Ok(Qa::Empty("https://jira.test/browse/PRJ-1".into())));
    let cases = [
        (
            "the same note ask stands",
            asked_before("story", "Ready to Test", true),
            None,
        ),
        (
            "a note ask for another target",
            asked_before("story", "Testing", true),
            Some("PRJ-1: asks for its QA note"),
        ),
        (
            "a move ask for the same target",
            asked_before("story", "Ready to Test", false),
            Some("PRJ-1: asks for its QA note"),
        ),
    ];
    for (name, before, want) in cases {
        let turned = owing(&story, &rows, Some(&before), &at)
            .decide(&known)
            .unwrap();
        assert!(matches!(turned.turn, Turn::Holds(_)), "{name}");
        assert_eq!(turned.line.as_deref(), want, "{name}");
    }
}

#[test]
fn a_move_ask_that_stands_for_the_same_target_is_kept_quietly_unless_fully_automatic() {
    let (one, rows, at) = (owed("pr"), wanted("ask"), in_progress());
    let before = asked_before("pr", "Pending", false);
    let turned = owing(&one, &rows, Some(&before), &at)
        .decide(&read_columns())
        .unwrap();
    assert_eq!(turned.turn, Turn::Holds(before.clone()));
    assert_eq!(turned.line, None);

    let other = asked_before("pr", "Testing", false);
    let turned = owing(&one, &rows, Some(&other), &at)
        .decide(&read_columns())
        .unwrap();
    assert_eq!(
        turned.line.as_deref(),
        Some("PRJ-1: asks to move to Pending")
    );

    let mut full = owing(&one, &rows, Some(&before), &at);
    full.full = true;
    assert_eq!(
        full.decide(&read_columns()).err(),
        Some(Need::Move("Pending".into()))
    );
}

#[test]
fn an_ask_kept_for_another_point_of_the_same_ticket_is_not_this_slots() {
    let (one, rows, at) = (owed("pr"), wanted("ask"), in_progress());
    let before = asked_before("merge", "Pending", false);
    let turned = owing(&one, &rows, Some(&before), &at)
        .decide(&read_columns())
        .unwrap();
    assert_eq!(
        turned.line.as_deref(),
        Some("PRJ-1: asks to move to Pending")
    );
}

#[test]
fn a_slot_stuck_at_another_status_than_where_the_ticket_stands_is_moved_again() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let before = json!({"issue": KEY, "point": "pr", "state": "stuck", "from": "To Do", "target": "Pending"});
    assert_eq!(
        owing(&one, &rows, Some(&before), &at)
            .decide(&read_columns())
            .err(),
        Some(Need::Move("Pending".into()))
    );
}

#[test]
fn a_stuck_flag_clears_when_done_or_past_its_target_with_columns_and_stays_without() {
    let columns = || -> Columns {
        [
            vec!["Pending".into()],
            vec!["Ready to Test".into()],
            vec!["Verified on Dev".into()],
            vec!["Closed".into()],
        ]
        .into_iter()
        .collect()
    };
    let story = owed("story");
    let rows = vec![("story", (Some("Ready to Test".into()), "ask".into()))];
    for (status, category, has_board, stays) in [
        ("Closed", "done", true, false),
        ("Verified on Dev", "indeterminate", true, false),
        ("Pending", "indeterminate", true, true),
        ("Verified on Dev", "indeterminate", false, true),
    ] {
        let at = Standing {
            status: status.into(),
            category: category.into(),
        };
        let stuck = json!({
            "issue": KEY,
            "point": "story",
            "state": "stuck",
            "from": status,
            "target": "Ready to Test",
        });
        let known = Known {
            columns: Fact::Read(has_board.then(columns)),
            wait: Fact::Read(None),
            qa: Some(Ok(Qa::Can)),
            ..Known::default()
        };
        let turned = owing(&story, &rows, Some(&stuck), &at)
            .decide(&known)
            .unwrap();
        let expected = if stays {
            Turn::Holds(stuck)
        } else {
            Turn::Passed
        };
        assert_eq!(turned.turn, expected, "{status}, board {has_board}");
    }
}

fn story_waiting_on(at: &Standing, known: &Known, before: Option<&Value>) -> Turned {
    let story = owed("story");
    let rows = vec![("story", (Some("Ready to Test".into()), "auto".into()))];
    owing(&story, &rows, before, at).decide(known).unwrap()
}

#[test]
fn a_story_move_still_ahead_waits_while_its_wait_stands_and_says_so_once() {
    let at = in_progress();
    let mut known = read_columns();
    known.wait = Fact::Read(Some(Wait::Finishing("PRJ-2".into())));
    let turned = story_waiting_on(&at, &known, None);
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(flag["state"], json!("waits"));
    assert_eq!(flag["said"], json!("Waits for PRJ-2 to finish."));
    assert_eq!(
        turned.line.as_deref(),
        Some("PRJ-1: waits for PRJ-2 to finish.")
    );
    let again = story_waiting_on(&at, &known, Some(flag));
    assert_eq!(again.line, None);
}

#[test]
fn a_story_already_past_its_move_is_passed_whatever_it_waits_on() {
    let columns: Columns = [
        vec!["In Progress".into()],
        vec!["Ready to Test".into()],
        vec!["Testing".into()],
    ]
    .into_iter()
    .collect();
    let known = Known {
        columns: Fact::Read(Some(columns)),
        wait: Fact::Read(Some(Wait::Finishing("PRJ-2".into()))),
        qa: Some(Ok(Qa::Can)),
        ..Known::default()
    };
    let at = Standing {
        status: "Testing".into(),
        category: "indeterminate".into(),
    };
    assert_eq!(story_waiting_on(&at, &known, None).turn, Turn::Passed);
}

#[test]
fn a_story_at_its_target_that_qa_cannot_test_still_waits_for_main() {
    let columns: Columns = [
        vec!["In Progress".into()],
        vec!["Ready to Test".into()],
        vec!["Closed".into()],
    ]
    .into_iter()
    .collect();
    let story = owed("story");
    let rows = vec![("story", (Some("Ready to Test".into()), "ask".into()))];
    let at = Standing {
        status: "Ready to Test".into(),
        category: "indeterminate".into(),
    };
    let mut known = Known {
        columns: Fact::Read(Some(columns)),
        wait: Fact::Read(Some(Wait::Finishing("PRJ-2".into()))),
        ..Known::default()
    };
    assert_eq!(
        owing(&story, &rows, None, &at).decide(&known).err(),
        Some(Need::Qa)
    );
    known.qa = Some(Ok(Qa::Cannot));
    let turned = owing(&story, &rows, None, &at).decide(&known).unwrap();
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(flag["state"], json!("waits"));
    assert_eq!(flag["said"], json!("Waits for PRJ-2 to finish."));
}

#[test]
fn a_move_jira_has_no_way_for_holds_stuck_and_one_with_nothing_left_passes() {
    let (one, rows, at) = (owed("pr"), wanted("auto"), in_progress());
    let mut known = read_columns();
    known.moved = Some(Ok(format!(
        "{STUCK} from In Progress to Pending.\nIt offers Done."
    )));
    let turned = owing(&one, &rows, None, &at).decide(&known).unwrap();
    let Turn::Holds(flag) = &turned.turn else {
        panic!("{turned:?}");
    };
    assert_eq!(flag["state"], json!("stuck"));
    assert_eq!(
        turned.line,
        Some(format!("PRJ-1: {STUCK} from In Progress to Pending."))
    );

    known.moved = Some(Ok(format!("{PAST} it already stands past Pending.")));
    let turned = owing(&one, &rows, None, &at).decide(&known).unwrap();
    assert_eq!(turned.turn, Turn::Passed);
}

#[test]
fn only_a_held_ask_that_carries_the_checks_leaves_the_column() {
    let carry = [(
        "hand",
        Turn::Holds(json!({"state": "asked", "carry": true})),
    )];
    assert_eq!(
        settle(Step::YourCall, None, &carry).decide().left,
        Some(Left {
            hand_at: None,
            closed: false,
        })
    );
    let plain = [("pr", Turn::Holds(json!({"state": "asked", "carry": false})))];
    assert_eq!(settle(Step::YourCall, None, &plain).decide().left, None);
}

#[test]
fn a_blocked_move_keeps_its_last_flag_and_a_wait_only_while_the_wait_stands() {
    let waits = json!({"column": "merged", "state": "waits", "said": "Waits for PRJ-2 to finish."});
    let asked = json!({"column": "merged", "state": "asked", "said": "Move it?"});
    let state_after = |wait_stands: bool, kept: &Value| {
        let turns = [("story", Turn::Blocked { wait_stands })];
        settle(Step::YourCall, Some(kept), &turns)
            .decide()
            .flag
            .map(|flag| flag["state"].clone())
    };
    assert_eq!(state_after(true, &waits), Some(json!("waits")));
    assert_eq!(state_after(false, &waits), None);
    assert_eq!(state_after(false, &asked), Some(json!("asked")));
}

#[test]
fn an_error_kept_is_recovered_once_the_new_flag_has_none() {
    let kept = json!({"column": "merged", "state": "failed", "error": true});
    let recovered = |flag: Value| {
        let turns = [("pr", Turn::Holds(flag))];
        settle(Step::YourCall, Some(&kept), &turns)
            .decide()
            .recovered
    };
    assert!(recovered(json!({"state": "asked", "error": false})));
    assert!(!recovered(json!({"state": "failed", "error": true})));
}

#[test]
fn a_blocked_move_with_nothing_kept_does_not_go_on_in_jira() {
    let turns = [("pr", Turn::Blocked { wait_stands: false })];
    let settled = settle(Step::MovingJira, None, &turns).decide();
    assert_eq!(settled.flag, None);
    assert_eq!(settled.next, None);
}
