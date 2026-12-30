use super::*;
use crate::prs::TicketPrs;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert!(matches!(prw_core::state::sound::<Step>(), Ok(())));
}

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["step", "question", "comment"]);
    for table in registry.tables() {
        table.check().unwrap();
    }
}

#[test]
fn the_jira_column_and_moving_in_jira() {
    let table = table();
    let leads = |from: &str, event: &str| {
        table
            .next_from(from)
            .find(|row| row.event == event)
            .map(|row| row.to)
    };
    assert_eq!(leads("finishing", "delivered"), Some("moving_jira"));
    assert_eq!(leads("over", "finished_late"), Some("moving_jira"));
    assert_eq!(leads("moving_jira", "in_jira"), Some("done"));
    assert_eq!(leads("moving_jira", "not_now"), Some("done"));
    assert_eq!(leads("moving_jira", "no_way"), Some("your_call"));
    assert_eq!(leads("your_call", "in_jira"), Some("done"));
    assert_eq!(leads("your_call", "not_now"), Some("done"));
    assert_eq!(leads("your_call", "way"), Some("moving_jira"));
    for (step, column) in [
        (Step::YourCall, Some(Column::Merged)),
        (Step::Read, Some(Column::Start)),
        (Step::Build, Some(Column::Start)),
        (Step::Stopped, Some(Column::Start)),
        (Step::Finishing, Some(Column::Start)),
        (Step::Local, Some(Column::Start)),
        (Step::Pr, Some(Column::PrOpened)),
        (Step::MovingJira, Some(Column::Merged)),
        (Step::Over, Some(Column::Merged)),
        (Step::Waits, None),
        (Step::Done, None),
        (Step::NotYours, None),
    ] {
        assert_eq!(step.jira(), column, "{step:?}");
    }
}

#[test]
fn work_began_at_each_step_where_work_was_done_or_runs() {
    let cases = [
        (Step::Read, false),
        (Step::Plan, true),
        (Step::Waits, false),
        (Step::PlanReady, true),
        (Step::Build, true),
        (Step::Test, true),
        (Step::Pr, true),
        (Step::Finishing, true),
        (Step::Local, true),
        (Step::MovingJira, false),
        (Step::YourCall, true),
        (Step::Done, false),
        (Step::Over, true),
        (Step::NotYours, false),
        (Step::Stopped, true),
        (Step::WaitingForGate, true),
    ];
    assert_eq!(cases.map(|(step, _)| step).as_slice(), Step::ALL);
    for (step, began) in cases {
        assert_eq!(step.began(), began, "{step:?}");
    }
}

#[test]
fn local_work_comes_only_after_finishing_with_a_part_by_hand() {
    let table = table();
    let leads = |from: &str, event: &str| {
        table
            .next_from(from)
            .find(|row| row.event == event)
            .map(|row| row.to)
    };
    assert_eq!(leads("finishing", "by_hand"), Some("local"));
    assert_eq!(leads("local", "worked"), Some("moving_jira"));
    assert_eq!(leads("local", "late"), Some("over"));
    for from in ["pr", "build", "moving_jira", "over"] {
        assert_eq!(leads(from, "by_hand"), None, "{from}");
    }
}

#[test]
fn local_has_a_jira_column_and_over_takes_worked() {
    let table = table();
    let leads = |from: &str, event: &str| {
        table
            .next_from(from)
            .find(|row| row.event == event)
            .map(|row| row.to)
    };
    assert_eq!(Step::Local.jira(), Some(Column::Start));
    assert_eq!(leads("plan", "by_hand"), Some("local"));
    assert_eq!(leads("plan_ready", "by_hand"), Some("local"));
    assert_eq!(leads("over", "worked"), Some("moving_jira"));
    assert_eq!(
        table.truth_of("local"),
        None,
        "a ticket with no code may be at To Do still"
    );
    assert_eq!(table.truth_of("moving_jira"), None);
    assert_eq!(table.truth_of("done"), None);
    assert_eq!(table.truth_of("finishing"), Some(DELIVERED_FACTS));
}

#[test]
fn a_waiting_subtask_names_its_sibling_once() {
    use prw_store::door::Call;
    use prw_types::statedir::StateDir;

    let path = std::env::temp_dir().join(format!("prw-step-waits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    Call {
        tbl: TABLE,
        key: "S-2",
        event: "wait",
        by: "session:S-2-plan",
        version: None,
        why: Some("wait"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1_000_000)
    .unwrap();
    let stage = crate::stage::Stage {
        conn: &conn,
        key: "S-2",
        prs: &TicketPrs::default(),
    }
    .of(&dir, None, Some("S-1"), false, None)
    .unwrap();
    assert_eq!(stage["text"], "Waits for S-1");
    drop(conn);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn only_a_plain_yours_stage_says_yours() {
    use prw_store::door::Call;
    use prw_types::statedir::StateDir;

    let path = std::env::temp_dir().join(format!("prw-step-yours-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (at, event) in [(1_000_000, "plan"), (1_000_060, "written")] {
        Call {
            tbl: TABLE,
            key: "S-3",
            event,
            by: "session:S-3-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, at)
        .unwrap();
    }
    let stage = |by_itself: bool| {
        crate::stage::Stage {
            conn: &conn,
            key: "S-3",
            prs: &TicketPrs::default(),
        }
        .of(&dir, None, None, by_itself, None)
        .unwrap()
    };
    let plain = stage(false);
    assert_eq!(plain["text"], "Plan ready · yours");
    assert_eq!(plain["yours"], true);
    let other = stage(true);
    assert!(other["text"]
        .as_str()
        .unwrap()
        .starts_with("Builds by itself"));
    assert!(
        other["yours"].is_null(),
        "a line that says more is not plain"
    );
    drop(conn);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn the_check_may_send_pr_opened_from_hand_pr_steps() {
    let may = |step: Step, who: Who| {
        step.links().iter().any(|link| {
            link.event == StepEvent::PrOpened && link.to == Step::Pr && who.is_among(link.by)
        })
    };
    for step in Step::HAND_PR {
        assert!(may(step, Who::Check), "{step:?}");
    }
    assert!(may(Step::Test, Who::Session("S-test")));
    assert!(!may(Step::Build, Who::Session("S-build")));
}

#[test]
fn not_built_moves_build_back_to_plan_ready_for_app_only() {
    let table = table();
    let row = table.row(Some("build"), "not_built", Who::App);
    assert_eq!(row.map(|row| row.to), Some("plan_ready"));
    assert!(row.is_some_and(|row| !row.drawn));
    assert!(table.row(Some("build"), "not_built", Who::You).is_none());
    assert!(table
        .row(Some("build"), "not_built", Who::Session("S-build"))
        .is_none());
    assert!(table.row(Some("test"), "not_built", Who::App).is_none());
}

#[test]
fn a_stopped_ticket_goes_back_to_its_step_for_you_never_for_a_late_session_word() {
    let mut registry = Registry::default();
    register(&mut registry);
    let table = registry.table(Step::TABLE).unwrap();
    let to = |event: &str, who: Who| {
        table
            .row(Some("stopped"), event, who)
            .map(|row| row.to.to_string())
    };
    for (event, back) in [
        ("resume", "read"),
        ("plan", "plan"),
        ("change_asked", "build"),
        ("test", "test"),
        ("pr_opened", "pr"),
    ] {
        assert_eq!(to(event, Who::You).as_deref(), Some(back), "{event}");
        assert_eq!(to(event, Who::App).as_deref(), Some(back), "{event}");
        assert_eq!(to(event, Who::Session("b")), None, "{event}");
    }
    assert_eq!(to("build_it", Who::You), None);
}
