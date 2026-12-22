use super::*;
use prw_core::session::Kind;

#[test]
fn the_merged_word_tells_only_the_last_merge_to_write_the_note() {
    use crate::prs::Pr;
    use serde_json::json;
    let rows = |third: &str| {
        let row = |key: &str, title: &str, category: &str| json!({"key": key, "title": title, "category": category, "mine": true, "subtask": true, "parent": {"key": "PRJ-1"}});
        vec![
            row("PRJ-2", "Two columns", "In Progress"),
            row("PRJ-3", "Tests only", third),
        ]
    };
    let pr = |number: &str, merged: bool| Pr {
        repo: "orders".into(),
        number: number.parse().unwrap(),
        merged,
        closed: false,
        state_since: None,
    };
    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("PRJ-2".into(), vec![pr("167", true)]),
        ("PRJ-3".into(), vec![pr("168", false)]),
    ]);

    let open_rows = rows("In Progress");
    let refs: Vec<&Value> = open_rows.iter().collect();
    let word = merged_word(
        "PRJ-2",
        "167",
        &StoryRows::of(&refs, "PRJ-1", &prs),
        Cli::Claude,
    );
    assert!(
        word.contains("not yours") && word.contains("skip"),
        "{word}"
    );
    assert!(word.contains("PRJ-3"), "names the open subtask: {word}");
    assert!(!word.contains("Two columns"), "no list: {word}");

    let prs: HashMap<String, Vec<Pr>> = HashMap::from([
        ("PRJ-2".into(), vec![pr("167", true)]),
        ("PRJ-3".into(), vec![pr("168", true)]),
    ]);
    let word = merged_word(
        "PRJ-3",
        "168",
        &StoryRows::of(&refs, "PRJ-1", &prs),
        Cli::Claude,
    );
    assert!(word.contains("- PRJ-2 Two columns (orders#167)"), "{word}");
    assert!(word.contains("- PRJ-3 Tests only (orders#168)"), "{word}");
    assert!(!word.contains("not yours"), "{word}");
    assert!(word.contains("`step PRJ-3 done --words <file>`"), "{word}");

    let lone = merged_word(
        "PRJ-9",
        "5",
        &StoryRows::of(&refs, "PRJ-9", &prs),
        Cli::Claude,
    );
    assert!(
        lone.contains("last merge of the story")
            && !lone.contains("not yours")
            && !lone.contains("- "),
        "{lone}"
    );
}

fn hearer_of(sessions: &[(&str, Kind)]) -> Option<Hearer> {
    let path = std::env::temp_dir().join(format!(
        "prw-hearer-{}-{}",
        std::process::id(),
        sessions.len()
    ));
    let dir = StateDir::new(&path);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    for (id, kind) in sessions {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let record = Record {
            kind: *kind,
            key: prw_sessions::SessionKey::parse("PRJ-1"),
            host: Some(sid.clone()),
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &record, false).unwrap();
        Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
    }
    let hearer = Ticket::of(&conn, "PRJ-1").merged_hearer(&conn).unwrap();
    drop(std::fs::remove_dir_all(path));
    hearer
}

#[test]
fn the_merged_word_goes_to_the_build_session_and_never_to_the_plan() {
    match hearer_of(&[("PRJ-1-plan", Kind::Plan)]) {
        Some(Hearer::Plan(plan)) => {
            assert_eq!(plan.id.as_str(), "PRJ-1-plan", "a build goes on from it");
        }
        _ => panic!("a plan alone must start a build session"),
    }
    match hearer_of(&[("PRJ-1-plan", Kind::Plan), ("PRJ-1-build", Kind::Build)]) {
        Some(Hearer::Build(build)) => assert_eq!(build.id.as_str(), "PRJ-1-build"),
        _ => panic!("the build session hears it"),
    }
    assert!(hearer_of(&[]).is_none());
}

#[test]
fn an_untouched_ticket_accepts_version_zero_and_refuses_stale_versions() {
    let ticket = Ticket::from_kept("PRJ-1", None);
    assert_eq!(ticket.version(), 0);
    assert_eq!(
        ticket
            .pinned(Some(prw_types::StateVersion::new(0)))
            .unwrap(),
        Some(0)
    );
    assert!(matches!(
        ticket.pinned(Some(prw_types::StateVersion::new(1))),
        Err(Error::Stale)
    ));
    assert_eq!(ticket.pinned(None).unwrap(), None);
    assert_eq!(
        serde_json::from_value::<prw_types::StateVersion>(serde_json::json!("0")).unwrap(),
        prw_types::StateVersion::new(0)
    );
    assert!(serde_json::from_value::<prw_types::StateVersion>(serde_json::json!("0.0")).is_err());
}

#[test]
fn the_steps_of_twenty_tickets_are_read_under_one_read_lock() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let rows: Vec<Value> = (1..=20)
        .map(|number| serde_json::json!({"key": format!("PRJ-{number}")}))
        .collect();
    let refs: Vec<&Value> = rows.iter().collect();

    let before = conn.read_locks();
    Ticket::with_steps(&conn, &refs);

    assert_eq!(conn.read_locks() - before, 1);
}

mod door_guards {
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;
    use prw_store::door::{Call, Kept};
    use prw_store::{claimed, keep, store};
    use prw_types::claim::{Claim, Holder};

    use super::*;
    use crate::flow::TABLE;

    const KEY: &str = "PRJ-2121";
    const T0: i64 = 1_762_074_000;

    fn setup() -> (Db, Registry) {
        let conn = store::open(std::path::Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        (conn, reg)
    }

    fn send(
        conn: &mut Db,
        reg: &Registry,
        event: &str,
        by: &str,
    ) -> Result<prw_store::door::Moved, prw_types::failure::Failure> {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, reg, T0)
    }

    fn put_open_pr(conn: &Db) {
        let picture = Picture {
            mine: true,
            ticket: KEY.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(conn)
            .put_picture(
                PR,
                "orders#138",
                T0,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
    }

    fn claim_by_board(conn: &Db) {
        let claim = Claim {
            holder: Holder::Tool("the board".into()),
            at: "2026-11-02T09:00:00Z".into(),
        };
        keep::Keep::on(conn)
            .note_put(claimed::NOTE, KEY, &claim.note().to_string())
            .unwrap();
    }

    #[test]
    fn a_ticket_with_a_pr_is_not_moved_into_plan_and_a_free_one_is() {
        let (mut conn, reg) = setup();
        send(&mut conn, &reg, "read", "you").unwrap();
        send(&mut conn, &reg, "claimed", "you").unwrap();
        send(&mut conn, &reg, "back_on_it", "you").unwrap();
        assert_eq!(
            Kept::read(&conn, TABLE, KEY).unwrap().unwrap().state,
            "plan"
        );

        send(&mut conn, &reg, "claimed", "you").unwrap();
        put_open_pr(&conn);
        for by in ["you", "check"] {
            let err = send(&mut conn, &reg, "back_on_it", by).unwrap_err();
            assert!(
                err.line
                    .contains("no plan session while someone is on the ticket"),
                "{by}: {}",
                err.line
            );
            let kept = Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
            assert_eq!(kept.state, "not_yours");
            assert!(kept.parked);
        }
    }

    #[test]
    fn the_door_refuses_a_plan_on_a_claimed_ticket() {
        let (mut conn, reg) = setup();
        send(&mut conn, &reg, "read", "you").unwrap();
        send(&mut conn, &reg, "claimed", "you").unwrap();
        claim_by_board(&conn);

        let err = send(&mut conn, &reg, "back_on_it", "you").unwrap_err();
        assert!(err.line.contains("is claimed by the board"), "{}", err.line);
        let kept = Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
        assert_eq!(kept.state, "not_yours");
        assert!(kept.parked);
    }

    #[test]
    fn a_move_from_read_to_plan_with_a_pr_is_parked_and_rule_errors_differ_from_missing_rows() {
        let (mut conn, reg) = setup();
        send(&mut conn, &reg, "read", "you").unwrap();
        put_open_pr(&conn);

        let ruled = send(&mut conn, &reg, "plan", "session:t").unwrap_err();
        assert!(
            ruled.line.contains("Planning")
                && ruled
                    .line
                    .contains("no plan session while someone is on the ticket")
                && !ruled.line.contains("not a next step"),
            "{}",
            ruled.line
        );
        let kept = Kept::read(&conn, TABLE, KEY).unwrap().unwrap();
        assert_eq!(kept.state, "read");
        assert!(kept.parked);

        let norow = send(&mut conn, &reg, "build_it", "you").unwrap_err();
        assert!(
            norow.line.contains("not a next step") && !norow.line.contains("no plan session"),
            "{}",
            norow.line
        );
    }
}

#[test]
fn agy_ticket_prompts_omit_the_prw_skill_prefix() {
    let comment = prw_core::jira::ticket::Comment::from_rest(&serde_json::json!({
        "id": "1",
        "author": {"displayName": "Alex"},
        "body": "Please check this."
    }));
    let comments = [&comment];
    let prs: HashMap<String, Vec<Pr>> = HashMap::new();
    let story = StoryRows::of(&[], "PRJ-9", &prs);
    for (prompt, cli) in [
        (build_it_word(Cli::Claude), Cli::Claude),
        (build_it_word(Cli::Agy), Cli::Agy),
        (merged_word("PRJ-9", "5", &story, Cli::Claude), Cli::Claude),
        (merged_word("PRJ-9", "5", &story, Cli::Agy), Cli::Agy),
        (
            crate::back::told("PRJ-9", &comments, Cli::Claude),
            Cli::Claude,
        ),
        (crate::back::told("PRJ-9", &comments, Cli::Agy), Cli::Agy),
        (crate::parts::build_it(Cli::Claude), Cli::Claude),
        (crate::parts::build_it(Cli::Agy), Cli::Agy),
        (
            crate::round::answer_word("PRJ-9", "Q: A", Cli::Claude),
            Cli::Claude,
        ),
        (
            crate::round::answer_word("PRJ-9", "Q: A", Cli::Agy),
            Cli::Agy,
        ),
    ] {
        match cli {
            Cli::Claude => assert!(prompt.contains("prw:prw-pr-implement"), "{prompt}"),
            Cli::Agy => {
                assert!(prompt.contains("prw-pr-implement"), "{prompt}");
                assert!(!prompt.contains("prw:prw-pr-implement"), "{prompt}");
            }
        }
    }
}

#[test]
fn a_ticket_moved_by_another_writer_is_not_moved_from_an_old_read() {
    let dir = std::env::temp_dir().join(format!("prw-ticket-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    crate::step::register(&mut reg);
    let call = |event| door::Call {
        tbl: TABLE,
        key: "PRJ-1",
        event,
        by: "session:PRJ-1-plan",
        version: None,
        why: None,
        job_kind: None,
    };
    call("plan").send(&mut conn, &reg, 100).unwrap();
    let ticket = Ticket::of(&conn, "PRJ-1");
    call("written").send(&mut conn, &reg, 101).unwrap();

    let moved = ticket.advance(
        &mut conn,
        &reg,
        StepEvent::Written,
        "late",
        Who::Session("PRJ-1-plan"),
        102,
    );

    assert!(matches!(moved, Err(Error::Stale)), "{moved:?}");
    let kept = door::Kept::read(&conn, TABLE, "PRJ-1").unwrap().unwrap();
    assert_eq!(
        (kept.state.as_str(), kept.version, kept.since),
        ("plan_ready", 2, 101)
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

fn reopen_at(conn: &mut Db, reg: &Registry, key: &str, at: i64) {
    for (event, by, t) in [
        ("plan", "session:p", at - 800),
        ("written", "session:p", at - 790),
        ("build_it", "you", at - 780),
        ("test", "session:b", at - 770),
        ("pr_opened", "session:b", at - 760),
        ("merged", "check", at - 750),
        ("delivered", "session:b", at - 745),
        ("in_jira", "check", at - 740),
        ("reopened", "check", at),
    ] {
        door::Call {
            tbl: TABLE,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, reg, t)
        .unwrap();
    }
}

fn put_session(conn: &mut Db, key: &str, id: &str, kind: Kind, began: i64) {
    let sid: prw_types::SessionId = id.parse().unwrap();
    let record = Record {
        kind,
        key: prw_sessions::SessionKey::parse(key),
        host: Some(sid.clone()),
        began,
        since: began,
        ..Record::new(sid.clone())
    };
    Record::claim(conn, &record, false).unwrap();
    Record::set_state(conn, &sid, prw_sessions::Session::Ended).unwrap();
}

#[test]
fn last_session_picks_the_reopened_round_and_keeps_build_over_local_in_first_round() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);

    put_session(&mut conn, "PRJ-4", "PRJ-4-orders-build", Kind::Build, 200);
    reopen_at(&mut conn, &reg, "PRJ-4", 900);
    put_session(&mut conn, "PRJ-4", "PRJ-4-orders-plan", Kind::Plan, 1000);

    let chosen = Ticket::of(&conn, "PRJ-4")
        .last_session(&conn)
        .unwrap()
        .unwrap();
    assert_eq!(chosen.id.as_str(), "PRJ-4-orders-plan");

    put_session(
        &mut conn,
        "PRJ-4",
        "PRJ-4-orders-build-2",
        Kind::Build,
        1100,
    );
    let chosen = Ticket::of(&conn, "PRJ-4")
        .last_session(&conn)
        .unwrap()
        .unwrap();
    assert_eq!(chosen.id.as_str(), "PRJ-4-orders-build-2");

    put_session(&mut conn, "PRJ-5", "PRJ-5-orders-build", Kind::Build, 200);
    put_session(&mut conn, "PRJ-5", "PRJ-5-orders-local", Kind::Local, 300);
    let guard = Ticket::of(&conn, "PRJ-5")
        .last_session(&conn)
        .unwrap()
        .unwrap();
    assert_eq!(guard.id.as_str(), "PRJ-5-orders-build");
}

#[test]
fn merged_hearer_picks_this_rounds_plan_and_falls_back_to_old_build_without_one() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);

    put_session(&mut conn, "PRJ-4", "PRJ-4-orders-build", Kind::Build, 200);
    reopen_at(&mut conn, &reg, "PRJ-4", 900);

    match Ticket::of(&conn, "PRJ-4").merged_hearer(&conn).unwrap() {
        Some(Hearer::Build(build)) => assert_eq!(build.id.as_str(), "PRJ-4-orders-build"),
        _ => panic!("reopened with no new session falls back to old build"),
    }

    put_session(&mut conn, "PRJ-4", "PRJ-4-orders-plan", Kind::Plan, 1000);
    match Ticket::of(&conn, "PRJ-4").merged_hearer(&conn).unwrap() {
        Some(Hearer::Plan(plan)) => assert_eq!(plan.id.as_str(), "PRJ-4-orders-plan"),
        _ => panic!("reopened with a new plan hears the merge on the new plan"),
    }
}

#[test]
fn a_ticket_is_on_the_prs_card_until_its_step_is_done_stopped_over_or_not_yours() {
    let mut off: Vec<&str> = Step::ALL
        .iter()
        .map(|step| step.def().id)
        .filter(|id| {
            let kept = prw_store::door::Kept {
                state: (*id).into(),
                version: 1,
                since: 0,
                job: String::new(),
                parked: false,
                why: String::new(),
            };
            !Ticket::from_kept("ABC-1", Some(kept)).on_prs_card()
        })
        .collect();
    off.sort_unstable();
    assert_eq!(off, ["done", "not_yours", "over", "stopped"]);
}

fn keep_live(conn: &mut Db, id: &str, key: &str) {
    let id: prw_types::SessionId = id.parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(key),
        ..Record::new(id)
    };
    Record::claim(conn, &record, false).unwrap();
}

#[test]
fn a_damaged_session_of_another_ticket_hides_no_session_and_is_logged_once() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    keep_live(&mut conn, "ORD-5-shop-build", "ORD-5");
    crate::runparts::keep_unread_session(&conn, "ORD-9-shop-build", "ORD-9");

    let (running, said) = log::captured(|| {
        conn.read_step(|| {
            let ticket = Ticket::of(&conn, "ORD-5");
            [ticket.starting(&conn), ticket.starting(&conn)]
        })
    });

    for one in running {
        assert_eq!(one.unwrap().id.as_str(), "ORD-5-shop-build");
    }
    let named: Vec<&String> = said
        .iter()
        .filter(|line| line.contains("ORD-9-shop-build"))
        .collect();
    assert_eq!(named.len(), 1, "{said:?}");
}

#[test]
fn a_build_session_that_cannot_be_read_never_hands_the_merge_to_the_plan() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let subtask = serde_json::json!({"key": "PRJ-4", "subtask": true, "parent": {"key": "PRJ-1"}});
    crate::read::Read::keep(
        &mut conn,
        std::sync::Arc::new(serde_json::json!({"rows": [subtask]})),
    );
    put_session(&mut conn, "PRJ-1", "PRJ-1-orders-plan", Kind::Plan, 100);
    put_session(&mut conn, "PRJ-4", "PRJ-4-orders-build", Kind::Build, 200);
    crate::runparts::damage_session(&conn, "PRJ-4-orders-build");

    let hearer = Ticket::of(&conn, "PRJ-4").merged_hearer(&conn);

    assert!(matches!(hearer, Err(Error::SessionsUnread(_))));
}
