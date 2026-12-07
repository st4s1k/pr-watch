use super::*;

fn pr(merged: bool, closed: bool) -> Pr {
    Pr {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(1),
        merged,
        closed,
    }
}

fn facts(prs: &[Pr], done: bool) -> Facts<'_> {
    Facts {
        mine: true,
        done,
        prs,
        blocker: None,
        claimed: false,
        on_it: None,
        reopened: None,
        work: WorkFlags {
            fixing: false,
            finishes: true,
            hand: false,
        },
        flags: TicketFlags {
            strayed: false,
            parts: false,
        },
    }
}

#[test]
fn a_ticket_at_finishing_with_finish_in_jira_off_goes_on_to_moving_in_jira() {
    let merged = [pr(true, true)];
    let mut off = facts(&merged, false);
    off.work.finishes = false;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::Delivered)
    );
    assert_eq!(off.event(Step::MovingJira), None, "it waits there for Jira");
}

#[test]
fn the_prs_decide_the_step_after_pr() {
    let (open, merged, closed) = (pr(false, false), pr(true, true), pr(false, true));
    assert_eq!(
        facts(std::slice::from_ref(&merged), false)
            .event(Step::Pr)
            .unwrap()
            .0,
        StepEvent::Merged
    );
    assert_eq!(
        facts(std::slice::from_ref(&closed), false)
            .event(Step::Pr)
            .unwrap()
            .0,
        StepEvent::PrClosed
    );
    assert_eq!(
        facts(&[merged.clone(), open.clone()], false).event(Step::Pr),
        None
    );
    assert_eq!(
        facts(&[closed], true).event(Step::Pr).unwrap().0,
        StepEvent::AllMerged
    );
    assert_eq!(
        facts(&[open], true).event(Step::Pr),
        None,
        "an open PR is not over"
    );
    assert_eq!(
        facts(&[merged], false).event(Step::Finishing),
        None,
        "the session finishes it"
    );
    assert_eq!(facts(&[], true).event(Step::Pr), None, "no PR to read");
    assert_eq!(
        facts(&[], true).event(Step::Plan).unwrap().0,
        StepEvent::AllMerged
    );
    assert_eq!(facts(&[], true).event(Step::Done), None, "done stays");
}

#[test]
fn a_done_ticket_reopened_in_jira_goes_back_to_plan() {
    let mut reopened = facts(&[], false);
    assert_eq!(reopened.event(Step::Done), None);
    reopened.reopened = Some("Jira says Reopened: back to Plan".into());
    assert_eq!(
        reopened.event(Step::Done),
        Some((
            StepEvent::Reopened,
            "Jira says Reopened: back to Plan".into()
        ))
    );
    reopened.mine = false;
    assert_eq!(reopened.event(Step::Done), None, "not yours: it stays done");
}

#[test]
fn a_waiting_subtask_goes_on_when_nothing_blocks_it() {
    let mut waiting = facts(&[], false);
    assert_eq!(
        waiting.event(Step::Waits).unwrap().0,
        StepEvent::SiblingDone
    );
    waiting.blocker = Some("ABC-2");
    assert_eq!(waiting.event(Step::Waits), None);
}

#[test]
fn a_waiting_subtask_with_someone_on_it_is_not_yours() {
    let mut waiting = facts(&[], false);
    waiting.on_it = Some("ABC-1: on it by hand: orders #138".into());
    assert_eq!(
        waiting.event(Step::Waits),
        Some((StepEvent::OnIt, "ABC-1: on it by hand: orders #138".into()))
    );
    assert_eq!(waiting.event(Step::NotYours), None, "and stays there");
}

#[test]
fn a_claim_holds_a_ticket_and_its_waiting_subtasks_where_they_are() {
    let mut claimed = facts(&[], false);
    claimed.claimed = true;
    assert_eq!(claimed.event(Step::NotYours), None);
    assert_eq!(claimed.event(Step::Waits), None);
}

#[test]
fn a_ticket_that_is_not_yours_is_left_and_taken_back() {
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    theirs.flags.strayed = true;
    assert_eq!(theirs.event(Step::Build).unwrap().0, StepEvent::Reassigned);
    assert_eq!(theirs.event(Step::Done), None);
    assert_eq!(
        facts(&[], false).event(Step::NotYours).unwrap().0,
        StepEvent::BackOnIt
    );
}

#[test]
fn finishing_with_finish_in_jira_off_goes_to_local_work_when_a_part_is_by_hand() {
    let merged = [pr(true, true)];
    let mut off = facts(&merged, false);
    off.work.finishes = false;
    off.work.hand = true;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::ByHand)
    );
    off.work.hand = false;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::Delivered)
    );
    assert_eq!(
        off.event(Step::Local),
        None,
        "it waits there for its session"
    );
}

#[test]
fn one_not_yours_read_moves_nothing_and_two_move_to_not_yours() {
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    for step in [Step::Build, Step::Test] {
        assert_eq!(theirs.event(step), None, "{step:?}");
    }
    theirs.flags.strayed = true;
    for step in [Step::Build, Step::Test] {
        assert_eq!(theirs.event(step).unwrap().0, StepEvent::Reassigned);
    }
}

#[test]
fn back_from_not_yours_with_an_open_pr_of_yours_goes_to_pr() {
    let mut open = pr(false, false);
    open.number = prw_types::PrNumber::new(287);
    assert_eq!(
        facts(std::slice::from_ref(&open), false).event(Step::NotYours),
        Some((StepEvent::PrOpened, "a PR of yours is open: #287".into()))
    );
    assert_eq!(
        facts(&[], false).event(Step::NotYours).unwrap().0,
        StepEvent::BackOnIt
    );
    for ended in [pr(true, true), pr(false, true)] {
        assert_eq!(
            facts(&[ended], false).event(Step::NotYours).unwrap().0,
            StepEvent::BackOnIt
        );
    }
}

#[test]
fn an_open_pr_of_yours_moves_a_working_ticket_to_pr() {
    let open = [pr(false, false)];
    for step in [Step::Plan, Step::PlanReady, Step::Build, Step::Test] {
        assert_eq!(
            facts(&open, false).event(step).unwrap().0,
            StepEvent::PrOpened,
            "{step:?}"
        );
        let mut claimed = facts(&open, false);
        claimed.claimed = true;
        assert_eq!(claimed.event(step), None, "{step:?} claimed");
        let mut parts = facts(&open, false);
        parts.flags.parts = true;
        assert_eq!(parts.event(step), None, "{step:?} parts");
    }
    for step in [Step::Read, Step::Waits] {
        let event = facts(&open, false).event(step).map(|(event, _)| event);
        assert_ne!(event, Some(StepEvent::PrOpened), "{step:?}");
    }
}

mod reads {
    use super::*;
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::store::Connection;
    use serde_json::json;

    fn go(conn: &mut Connection, reg: &Registry, key: &str, events: &[&str]) {
        for event in events {
            Call {
                tbl: TABLE,
                key,
                event,
                by: if *event == "build_it" || *event == "claimed" {
                    "you"
                } else {
                    "session:S-build"
                },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(conn, reg, 1_000_000)
            .unwrap();
        }
    }

    fn row(key: &str, mine: bool) -> Value {
        json!({"key": key, "title": "t", "mine": mine, "components": [], "status": "In Progress"})
    }

    #[test]
    fn the_check_over_the_reads_of_2026_12_04() {
        let path = std::env::temp_dir().join(format!("prw-flow-reads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(path.clone());
        std::fs::write(
            state_dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/ops", "name": "ops"}]}).to_string(),
        )
        .unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        go(
            &mut conn,
            &reg,
            "API-6205",
            &["plan", "written", "build_it", "test"],
        );
        go(&mut conn, &reg, "API-6206", &["plan"]);
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let flow = Flow {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
            reg: &reg,
            now: 1_000_000,
        };
        let step =
            |conn: &Connection, key: &str| Ticket::of(conn, key).kept_state().map(String::from);
        let read = |conn: &mut Connection, mine: bool| {
            let rows = [row("API-6205", mine)];
            let refs: Vec<&Value> = rows.iter().collect();
            flow.pass(conn, &refs, false)
        };
        for mine in [true, false, true] {
            assert_eq!(read(&mut conn, mine), Vec::<String>::new());
            assert_eq!(step(&conn, "API-6205").as_deref(), Some("test"));
        }
        assert_eq!(read(&mut conn, false), Vec::<String>::new());
        let lines = read(&mut conn, false);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(step(&conn, "API-6205").as_deref(), Some("not_yours"));

        let picture = prw_pr::picture::Picture {
            mine: true,
            ticket: "API-6206".parse().ok(),
            ..prw_pr::picture::Picture::default()
        };
        prw_store::keep::Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                "ops#287",
                1_000_000,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        let rows = [row("API-6206", true)];
        let refs: Vec<&Value> = rows.iter().collect();
        let lines = flow.pass(&mut conn, &refs, false);
        assert_eq!(step(&conn, "API-6206").as_deref(), Some("pr"), "{lines:?}");
        assert!(
            lines[0].ends_with("a PR of yours is open: #287"),
            "{lines:?}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn jira_done_ends_a_ticket_at_every_kind_of_step() {
        let path = std::env::temp_dir().join(format!("prw-flow-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        go(
            &mut conn,
            &reg,
            "PRJ-1",
            &["read", "plan", "written", "build_it", "test"],
        );
        go(&mut conn, &reg, "PRJ-2", &["wait"]);
        go(&mut conn, &reg, "PRJ-3", &["plan", "claimed"]);
        go(&mut conn, &reg, "PRJ-4", &["plan"]);
        let refused = Call {
            tbl: TABLE,
            key: "PRJ-4",
            event: "pr_opened",
            by: "session:t",
            version: None,
            why: Some("bad"),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000);
        assert!(refused.is_err());
        assert!(Ticket::of(&conn, "PRJ-4").is_parked());
        go(
            &mut conn,
            &reg,
            "PRJ-5",
            &["plan", "written", "build_it", "test", "pr_opened", "merged"],
        );
        let merged = prw_pr::picture::Picture {
            mine: true,
            ticket: "PRJ-5".parse().ok(),
            merged: true,
            closed: true,
            ..prw_pr::picture::Picture::default()
        };
        prw_store::keep::Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                "ops#288",
                1_000_000,
                &serde_json::to_string(&merged).unwrap(),
            )
            .unwrap();
        go(&mut conn, &reg, "PRJ-6", &["plan"]);

        let story = |key: &str, category: &str| json!({"key": key, "title": "A story", "mine": true, "components": [], "category": category, "status": category});
        let rows = [
            story("PRJ-1", read::DONE),
            story("PRJ-2", read::DONE),
            story("PRJ-3", read::DONE),
            story("PRJ-4", read::DONE),
            story("PRJ-5", read::DONE),
            story("PRJ-6", read::PROGRESS),
        ];
        let refs: Vec<&Value> = rows.iter().collect();
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let flow = Flow {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
            reg: &reg,
            now: 1_000_010,
        };
        flow.pass(&mut conn, &refs, false);

        for key in ["PRJ-1", "PRJ-2", "PRJ-3", "PRJ-4", "PRJ-5"] {
            assert_eq!(Ticket::of(&conn, key).kept_state(), Some("done"), "{key}");
        }
        assert!(
            !Ticket::of(&conn, "PRJ-4").is_parked(),
            "a move clears the mark"
        );
        assert_eq!(
            Ticket::of(&conn, "PRJ-6").kept_state(),
            Some("plan"),
            "Jira is not Done"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
