use super::*;
use crate::mover::Qa;
use crate::rules::moves::{Fact, Known, Need, Owing, Row, Turn};
use crate::rules::movesdue::{DoneHand, DuePlan, MoveRow};
use crate::standing::Owed;
use crate::step::Step;

fn sub(key: &str, finished: bool, merged_at: Option<i64>, place: Place) -> OwnSubtask {
    OwnSubtask {
        key: key.into(),
        finished,
        merged_at,
        place,
    }
}

struct Case {
    name: &'static str,
    finish_in_jira: bool,
    story_yours: bool,
    story_status: Option<&'static str>,
    merge_status: Option<&'static str>,
    teammates: Teammates,
    own: Vec<OwnSubtask>,
    this: &'static str,
    this_place: Place,
    story_reached: bool,
    qa: Option<QaAnswer>,
    run: Option<MainRun>,
    want: StandIn,
}

impl Case {
    fn base(name: &'static str) -> Self {
        Self {
            name,
            finish_in_jira: true,
            story_yours: true,
            story_status: Some("Ready to Test"),
            merge_status: Some("Closed"),
            teammates: Teammates::Open,
            own: vec![sub("ABC-14", true, Some(200), Place::Before)],
            this: "ABC-14",
            this_place: Place::Before,
            story_reached: false,
            qa: Some(QaAnswer::Can),
            run: Some(MainRun::Green),
            want: StandIn::StoryRow,
        }
    }
}

#[test]
fn standin_table_covers_every_rule_row() {
    let cases = vec![
        Case::base("one own subtask, teammate open, QA can, run green -> story row"),
        Case {
            own: vec![
                sub("ABC-13", true, Some(100), Place::Done),
                sub("ABC-14", true, Some(200), Place::Before),
            ],
            this: "ABC-14",
            want: StandIn::StoryRow,
            ..Case::base("two own both finished, last -> story row")
        },
        Case {
            own: vec![
                sub("ABC-13", true, Some(100), Place::Before),
                sub("ABC-14", true, Some(200), Place::Before),
            ],
            this: "ABC-13",
            want: StandIn::AsToday,
            ..Case::base("two own both finished, not last -> as today")
        },
        Case {
            own: vec![
                sub("ABC-13", true, Some(100), Place::Before),
                sub("ABC-14", false, None, Place::Before),
            ],
            this: "ABC-13",
            want: StandIn::AsToday,
            ..Case::base("two own, one unfinished -> finished one as today")
        },
        Case {
            qa: Some(QaAnswer::Cannot),
            want: StandIn::AsToday,
            ..Case::base("For QA No -> as today")
        },
        Case {
            qa: Some(QaAnswer::Empty),
            want: StandIn::AsToday,
            ..Case::base("For QA empty or not yet -> as today")
        },
        Case {
            run: Some(MainRun::Waiting),
            want: StandIn::WaitRun,
            ..Case::base("main run running or red -> waits")
        },
        Case {
            run: None,
            want: StandIn::NeedRun,
            ..Case::base("main run unread while behind -> asks for run")
        },
        Case {
            this_place: Place::At,
            run: None,
            want: StandIn::StoryRow,
            ..Case::base("already at story status -> story row without reading run")
        },
        Case {
            teammates: Teammates::Ended,
            this_place: Place::At,
            story_reached: false,
            want: StandIn::Stay,
            ..Case::base("teammate ended, own at Ready to Test, story behind -> stay")
        },
        Case {
            teammates: Teammates::Ended,
            this_place: Place::At,
            story_reached: true,
            want: StandIn::AsToday,
            ..Case::base("teammate ended, own at Ready to Test, story reached -> closed")
        },
        Case {
            teammates: Teammates::Ended,
            this_place: Place::Past,
            story_reached: true,
            want: StandIn::Stay,
            ..Case::base("teammate ended, own in Testing -> stay")
        },
        Case {
            teammates: Teammates::Ended,
            this_place: Place::Before,
            story_reached: true,
            want: StandIn::AsToday,
            ..Case::base("teammate ended, own in Pending -> as today")
        },
        Case {
            teammates: Teammates::None,
            want: StandIn::AsToday,
            ..Case::base("no teammate subtask or unassigned only -> as today")
        },
        Case {
            story_yours: false,
            want: StandIn::AsToday,
            ..Case::base("story not yours -> as today")
        },
        Case {
            finish_in_jira: false,
            want: StandIn::AsToday,
            ..Case::base("Finish in Jira off -> as today")
        },
        Case {
            story_status: None,
            want: StandIn::AsToday,
            ..Case::base("story row dash -> as today")
        },
        Case {
            merge_status: None,
            want: StandIn::AsToday,
            ..Case::base("merge row dash -> as today")
        },
        Case {
            own: vec![
                sub("ABC-13", true, Some(200), Place::Before),
                sub("ABC-14", true, Some(200), Place::Before),
            ],
            this: "ABC-14",
            want: StandIn::StoryRow,
            ..Case::base("same merge time -> larger key is last")
        },
        Case {
            own: vec![
                sub("ABC-13", true, Some(200), Place::Before),
                sub("ABC-14", true, Some(200), Place::Before),
            ],
            this: "ABC-13",
            want: StandIn::AsToday,
            ..Case::base("same merge time -> smaller key is not last")
        },
        Case {
            own: vec![
                sub("ABC-13", true, Some(100), Place::Done),
                sub("ABC-14", true, None, Place::At),
            ],
            this: "ABC-14",
            this_place: Place::At,
            run: None,
            want: StandIn::StoryRow,
            ..Case::base("pruned picture stays last when already at story status")
        },
    ];

    for case in cases {
        let ctx = Context {
            finish_in_jira: case.finish_in_jira,
            story_yours: case.story_yours,
            story_status: case.story_status,
            merge_status: case.merge_status,
            teammates: case.teammates,
            own: &case.own,
            this: case.this,
            this_place: case.this_place,
            story_reached: case.story_reached,
        };
        assert_eq!(ctx.decide(case.qa, case.run), case.want, "{}", case.name);
    }
}

#[test]
fn standin_moves_once_across_three_checks_and_never_swings() {
    let columns: Columns = [
        vec!["To Do".into()],
        vec!["In Progress".into()],
        vec!["Pending".into()],
        vec!["Ready to Test".into()],
        vec!["Testing".into()],
        vec!["Closed".into()],
    ]
    .into_iter()
    .collect();
    let owed = Owed {
        issue: "ABC-14".into(),
        point: "merge",
        words: "Its PR merged",
    };
    let wanted: Vec<(&'static str, Row)> = vec![
        ("merge", (Some("Closed".into()), "auto".into())),
        ("story", (Some("Ready to Test".into()), "auto".into())),
    ];
    let make_input = |status: &str| StandInInput {
        finish_in_jira: true,
        story_yours: true,
        teammates: Teammates::Open,
        own: vec![OwnSubtaskRaw {
            key: "ABC-14".into(),
            finished: true,
            merged_at: Some(200),
            at: Standing {
                status: status.into(),
                category: "indeterminate".into(),
            },
        }],
        story_at: Standing {
            status: "In Progress".into(),
            category: "indeterminate".into(),
        },
        story_moved: false,
    };

    let at1 = Standing {
        status: "Pending".into(),
        category: "indeterminate".into(),
    };
    let slot1 = Owing {
        owed: &owed,
        carries: false,
        wanted: &wanted,
        before: None,
        at: &at1,
        again: false,
        full: false,
        now: 1000,
        standin: Some(make_input("Pending")),
    };
    let known1 = Known {
        columns: Fact::Read(Some(columns.iter().cloned().collect::<Columns>())),
        qa: Some(Ok(Qa::Can)),
        wait: Fact::Read(None),
        ..Known::default()
    };
    assert_eq!(
        slot1.decide(&known1).err(),
        Some(Need::Move("Ready to Test".into()))
    );

    let at2 = Standing {
        status: "Ready to Test".into(),
        category: "indeterminate".into(),
    };
    let slot2 = Owing {
        owed: &owed,
        carries: false,
        wanted: &wanted,
        before: None,
        at: &at2,
        again: false,
        full: false,
        now: 1060,
        standin: Some(make_input("Ready to Test")),
    };
    let known2 = Known {
        columns: Fact::Read(Some(columns.iter().cloned().collect::<Columns>())),
        qa: Some(Ok(Qa::Can)),
        ..Known::default()
    };
    assert_eq!(
        slot2.decide(&known2).map(|t| t.turn),
        Ok(Turn::At("Ready to Test".into()))
    );

    let at3 = Standing {
        status: "Testing".into(),
        category: "indeterminate".into(),
    };
    let slot3 = Owing {
        owed: &owed,
        carries: false,
        wanted: &wanted,
        before: None,
        at: &at3,
        again: false,
        full: false,
        now: 1120,
        standin: Some(make_input("Testing")),
    };
    let known3 = Known {
        columns: Fact::Read(Some(columns)),
        ..Known::default()
    };
    assert_eq!(slot3.decide(&known3).map(|t| t.turn), Ok(Turn::Passed));
}

fn ended_standin(story_moved: bool) -> StandInInput {
    StandInInput {
        finish_in_jira: true,
        story_yours: true,
        teammates: Teammates::Ended,
        own: Vec::new(),
        story_at: Standing {
            status: "In Progress".into(),
            category: "indeterminate".into(),
        },
        story_moved,
    }
}

fn ready_to_test() -> Standing {
    Standing {
        status: "Ready to Test".into(),
        category: "indeterminate".into(),
    }
}

fn walk() -> Known {
    let columns: Columns = [
        vec!["In Progress".into()],
        vec!["Ready to Test".into()],
        vec!["Closed".into()],
    ]
    .into_iter()
    .collect();
    Known {
        columns: Fact::Read(Some(columns)),
        qa: Some(Ok(Qa::Can)),
        wait: Fact::Read(None),
        ..Known::default()
    }
}

#[test]
fn after_teammates_ended_a_subtask_at_the_story_status_moves_on_once_the_story_moved() {
    let owed = Owed {
        issue: "ABC-14".into(),
        point: "merge",
        words: "Its PR merged",
    };
    let wanted: Vec<(&'static str, Row)> = vec![
        ("merge", (Some("Closed".into()), "auto".into())),
        ("story", (Some("Ready to Test".into()), "auto".into())),
    ];
    let at = ready_to_test();
    let slot = |story_moved: bool, carries: bool| Owing {
        owed: &owed,
        carries,
        wanted: &wanted,
        before: None,
        at: &at,
        again: false,
        full: false,
        now: 1000,
        standin: Some(ended_standin(story_moved)),
    };
    assert_eq!(
        slot(true, false).decide(&walk()).err(),
        Some(Need::Move("Closed".into()))
    );
    assert_eq!(
        slot(false, false).decide(&walk()).map(|t| t.turn),
        Ok(Turn::Passed)
    );
    let carried = slot(false, true).decide(&walk()).unwrap();
    assert!(matches!(carried.turn, Turn::Holds(_)), "{carried:?}");
    assert_eq!(
        carried.line.as_deref(),
        Some("ABC-14: asks to move to Closed")
    );
}

#[test]
fn of_subtasks_merged_together_the_higher_ticket_number_is_the_last() {
    let own = [
        sub("PRJ-10", true, Some(200), Place::At),
        sub("PRJ-9", true, Some(200), Place::At),
    ];
    assert_eq!(last_own(&own), Some("PRJ-10"));
    let unplaced = [
        sub("PRJ-10", true, Some(200), Place::Before),
        sub("PRJ-9", true, Some(200), Place::Before),
    ];
    assert_eq!(last_own(&unplaced), Some("PRJ-10"));
}

#[test]
fn two_own_subtasks_finished_together_at_the_target_name_the_higher_number_last() {
    for (lower, higher) in [("ABC-9", "ABC-10"), ("ABC-2", "ABC-10"), ("ABC-8", "ABC-9")] {
        let own = vec![
            sub(lower, true, Some(500), Place::At),
            sub(higher, true, Some(500), Place::At),
        ];
        assert_eq!(last_own(&own), Some(higher), "{lower} and {higher}");
    }
}

struct Finish {
    key: &'static str,
    merged_at: Option<i64>,
}

fn finish(key: &'static str, merged_at: Option<i64>) -> Finish {
    Finish { key, merged_at }
}

#[test]
fn the_stand_in_and_the_storys_move_name_the_same_last_subtask() {
    for (pair, last) in [
        (
            [finish("ABC-9", Some(200)), finish("ABC-10", Some(100))],
            "ABC-9",
        ),
        (
            [finish("ABC-9", Some(500)), finish("ABC-10", Some(500))],
            "ABC-10",
        ),
        ([finish("ABC-9", None), finish("ABC-10", None)], "ABC-10"),
    ] {
        let own: Vec<OwnSubtask> = pair
            .iter()
            .map(|one| sub(one.key, true, one.merged_at, Place::At))
            .collect();
        let rows: Vec<MoveRow<'static>> = pair
            .iter()
            .map(|one| MoveRow {
                key: one.key,
                owes: true,
                step: Some(Step::Done),
                finished: true,
                story: Some("ABC-1"),
                hand: DoneHand::default(),
                status: "Ready to Test",
                merged_at: one.merged_at,
            })
            .collect();
        let moved: Vec<&str> = DuePlan {
            rows: &rows,
            target: Some("Ready to Test"),
        }
        .due()
        .iter()
        .filter(|due| due.done.last)
        .map(|due| due.key)
        .collect();
        assert_eq!(last_own(&own), Some(last), "stand-in, {last}");
        assert_eq!(moved, vec![last], "story's move, {last}");
    }
}
