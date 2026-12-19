use super::*;

const KEY: &str = "PRJ-4";

fn planned(by_hand: bool, room: usize, idle: Option<bool>) -> Planned<'static> {
    Planned {
        key: KEY,
        fresh: true,
        blocked: false,
        by_hand,
        room,
        idle,
    }
}

fn starts(start: Start) -> Decision {
    Decision {
        changes: Vec::new(),
        actions: vec![Action::StartSession {
            key: KEY.into(),
            start,
        }],
    }
}

#[test]
fn a_fresh_ticket_with_room_starts_its_plan() {
    assert_eq!(planned(false, 1, None).decide(), Ok(starts(Start::Plan)));
    assert_eq!(planned(false, 0, None).decide(), Ok(Decision::default()));
}

#[test]
fn a_ticket_already_seen_is_left_alone() {
    let mut seen = planned(false, 1, None);
    seen.fresh = false;
    assert_eq!(seen.decide(), Ok(Decision::default()));
}

#[test]
fn a_blocked_ticket_waits_for_its_sibling_unless_started_by_hand() {
    let mut blocked = planned(false, 1, None);
    blocked.blocked = true;
    assert_eq!(
        blocked.decide(),
        Ok(Decision {
            changes: Vec::new(),
            actions: vec![Action::WaitForSibling(KEY.into())],
        })
    );
    blocked.by_hand = true;
    assert_eq!(blocked.decide(), Ok(Decision::default()));
}

#[test]
fn a_ticket_started_by_hand_asks_whether_it_is_idle_and_starts_only_then() {
    assert_eq!(planned(true, 1, None).decide(), Err(NeedsIdle));
    assert_eq!(
        planned(true, 1, Some(true)).decide(),
        Ok(starts(Start::Plan))
    );
    assert_eq!(
        planned(true, 1, Some(false)).decide(),
        Ok(Decision::default())
    );
    assert_eq!(planned(true, 0, None).decide(), Ok(Decision::default()));
}

#[test]
fn a_ready_plan_is_built_unless_a_claim_holds_it_or_a_failed_start_waits() {
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: None,
            now: 1000,
        }
        .decide(),
        starts(Start::Build)
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: true,
            failed_at: None,
            now: 1000,
        }
        .decide(),
        Decision::default()
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: Some(500),
            now: 500 + RETRY_WAIT - 1,
        }
        .decide(),
        Decision::default()
    );
    assert_eq!(
        Ready {
            key: KEY,
            held: false,
            failed_at: Some(500),
            now: 500 + RETRY_WAIT,
        }
        .decide(),
        starts(Start::Build)
    );
}

fn row(key: &'static str) -> AutoRow<'static> {
    AutoRow {
        key,
        parent: None,
        story: None,
        mine: true,
        category: AutoCategory::Todo,
        active_sprint: true,
        blockers: Vec::new(),
        freshness: AutoFresh::Open,
        nobody_on_progress: true,
    }
}

#[test]
fn plannable_excludes_parent_stories_and_outside_blockers() {
    let mut story = row("PRJ-1");
    story.category = AutoCategory::Progress;
    let mut sub = row("PRJ-2");
    sub.parent = Some("PRJ-1");
    sub.story = Some("PRJ-1");
    sub.blockers = vec!["PRJ-3"];
    let mut same_story = row("PRJ-3");
    same_story.parent = Some("PRJ-1");
    same_story.story = Some("PRJ-1");
    let mut outside_blocked = row("PRJ-4");
    outside_blocked.story = Some("PRJ-1");
    outside_blocked.blockers = vec!["PRJ-9"];
    let rows = vec![story, sub, same_story, outside_blocked];
    let plan = AutoPlan {
        rows: &rows,
        enabled: true,
        read_ok: true,
    };
    assert!(!plan.plannable(&rows[0]));
    assert!(plan.plannable(&rows[1]));
    assert!(plan.plannable(&rows[2]));
    assert!(!plan.plannable(&rows[3]));
}

#[test]
fn queue_filters_plannable_fresh_unblocked_and_idle_progress_tickets() {
    let todo = row("PRJ-10");
    let mut seen = row("PRJ-11");
    seen.freshness = AutoFresh::Seen;
    let mut blocked = row("PRJ-12");
    blocked.freshness = AutoFresh::SiblingBlocked;
    let mut busy_progress = row("PRJ-13");
    busy_progress.category = AutoCategory::Progress;
    busy_progress.nobody_on_progress = false;
    let mut free_progress = row("PRJ-14");
    free_progress.category = AutoCategory::Progress;
    let rows = vec![todo, seen, blocked, busy_progress, free_progress];

    assert_eq!(
        AutoPlan {
            rows: &rows,
            enabled: true,
            read_ok: true
        }
        .queue(),
        vec!["PRJ-10", "PRJ-14"]
    );
    assert_eq!(
        AutoPlan {
            rows: &rows,
            enabled: false,
            read_ok: true
        }
        .queue(),
        Vec::<String>::new()
    );
    assert_eq!(
        AutoPlan {
            rows: &rows,
            enabled: true,
            read_ok: false
        }
        .queue(),
        Vec::<String>::new()
    );
}

#[test]
fn room_subtracts_busy_steps_from_most_and_ready_keys_sort_by_key() {
    assert!(AutoPlan::is_busy("read"));
    assert!(AutoPlan::is_busy("plan_ready"));
    assert!(!AutoPlan::is_busy("pr"));
    assert_eq!(AutoPlan::room(2, 1), 1);
    assert_eq!(AutoPlan::room(1, 3), 0);
    let tickets = [
        ReadyTicket {
            key: "PRJ-3",
            step_id: "plan_ready",
        },
        ReadyTicket {
            key: "PRJ-1",
            step_id: "read",
        },
        ReadyTicket {
            key: "PRJ-2",
            step_id: "plan_ready",
        },
    ];
    assert_eq!(
        Ready::sorted_keys(tickets.iter().copied()),
        vec!["PRJ-2", "PRJ-3"]
    );
}

#[test]
fn room_saturates_at_zero_when_busy_exceeds_most() {
    assert_eq!(AutoPlan::room(0, 2), 0);
    assert_eq!(AutoPlan::room(2, 5), 0);
}

#[test]
fn is_busy_marks_active_work_steps_only() {
    assert!(AutoPlan::is_busy("read"));
    assert!(AutoPlan::is_busy("plan_ready"));
    assert!(AutoPlan::is_busy("build"));
    assert!(!AutoPlan::is_busy("done"));
}

#[test]
fn can_queue_requires_enabled_and_read_ok() {
    assert!(AutoPlan::can_queue(true, true));
    assert!(!AutoPlan::can_queue(false, true));
    assert!(!AutoPlan::can_queue(true, false));
}
