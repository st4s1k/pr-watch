use super::*;
use crate::mysession;
use crate::runparts::RunParts;
use prw_core::cli::provider::MockProvider;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::door::Call;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

fn is_key(key: &str) -> bool {
    key.parse::<prw_types::TicketKey>().is_ok()
}

#[test]
fn a_jira_key_is_letters_a_dash_and_digits() {
    assert!(is_key("ABC-7953"));
    assert!(is_key("A1-2"));
    assert!(!is_key("abc-1"));
    assert!(!is_key("ABC-"));
    assert!(!is_key("ABC1"));
    assert!(!is_key("nonsense"));
}

mod list {
    use super::*;
    use prw_sessions::options::{Job, Pass};

    fn name(kind: Kind, ticket: &str) -> String {
        Job {
            kind,
            repo: "orders",
            pr: "",
            ticket,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
            model: None,
        }
        .name()
    }

    fn record(id: &str, state: &str) -> Record {
        Record {
            state: state.into(),
            ..Record::new(id.parse().unwrap())
        }
    }

    fn claim(by: Option<&str>, own: Option<&str>) -> Vec<(TicketKey, claimed::Note)> {
        let mut note = json!({"at": "2026-11-19T14:02:00Z"});
        if let Some(by) = by {
            note["by"] = json!(by);
        }
        if let Some(why) = own {
            note["own"] = json!(why);
        }
        let kept = claimed::Note {
            text: note.to_string(),
            claim: Some(Claim::read(&note)),
        };
        vec![("ABC-101".parse().unwrap(), kept)]
    }

    fn unreadable(key: &str) -> (TicketKey, claimed::Note) {
        let kept = claimed::Note {
            text: "not json".into(),
            claim: None,
        };
        (key.parse().unwrap(), kept)
    }

    fn listed(
        claims: &[(TicketKey, claimed::Note)],
        records: &[Record],
        running: &[String],
    ) -> String {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let said = Claims::list(claims, records, running);
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        said
    }

    #[test]
    fn a_claim_by_a_running_session_says_its_name_time_and_live() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "running")], &[]);
        assert_eq!(
            said,
            format!("ABC-101  {id}  since Thu 19 Nov 14:02  live\n")
        );
    }

    #[test]
    fn a_claim_by_a_session_of_yours_that_runs_is_live() {
        let said = listed(
            &claim(Some("ABC-101-orders"), None),
            &[],
            &["ABC-101-orders".into()],
        );
        assert!(said.ends_with("  live\n"), "{said}");
    }

    #[test]
    fn a_claim_whose_session_ended_says_ended() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "ended")], &[]);
        assert!(said.ends_with("  ended\n"), "{said}");
    }

    #[test]
    fn a_start_claim_names_the_newest_mine_session_of_its_ticket() {
        let (old, new) = (
            name(Kind::Mine, "ABC-101"),
            name(Kind::Mine, "ABC-101") + "-2",
        );
        let mine = |id: &str, began| Record {
            kind: Kind::Mine,
            key: prw_sessions::SessionKey::parse("ABC-101"),
            began,
            ..record(id, "running")
        };
        let by = Some(mysession::BY);
        let said = listed(&claim(by, None), &[mine(&old, 10), mine(&new, 20)], &[]);
        assert!(said.contains(&format!("  {new}  ")), "{said}");
        let said = listed(&claim(by, None), &[], &[]);
        assert!(said.contains("  Start in my session  ") && said.ends_with("  no session\n"));
    }

    #[test]
    fn a_claim_by_a_tool_or_terminal_with_no_session_says_no_session() {
        let tool = listed(&claim(Some("the board"), None), &[], &[]);
        assert!(tool.ends_with("  no session\n"), "{tool}");
        let term = listed(&claim(None, None), &[], &[]);
        assert_eq!(
            term,
            "ABC-101  a terminal  since Thu 19 Nov 14:02  no session\n"
        );
    }

    #[test]
    fn a_yielded_claim_says_its_reason() {
        let said = listed(&claim(Some("a terminal"), Some("needs a DBA")), &[], &[]);
        assert!(said.ends_with("  yielded: needs a DBA\n"), "{said}");
    }

    #[test]
    fn a_claim_that_cannot_be_read_says_how_to_free_it_alone_and_beside_a_good_one() {
        assert_eq!(
            listed(&[unreadable("ABC-101")], &[], &[]),
            "ABC-101  its claim cannot be read  free it: ticket-workflow unclaim-ticket ABC-101\n"
        );

        let mut both = vec![unreadable("ABC-99")];
        both.extend(claim(None, None));
        assert_eq!(
            listed(&both, &[], &[]),
            "ABC-99  its claim cannot be read  free it: ticket-workflow unclaim-ticket ABC-99\n\
             ABC-101  a terminal  since Thu 19 Nov 14:02  no session\n"
        );
    }

    #[test]
    fn nothing_claimed_says_every_ticket_is_free() {
        assert_eq!(
            listed(&[], &[], &[]),
            "Nothing is claimed. PR Watch may work on every ticket of yours.\n"
        );
    }
}

mod own_task {
    use super::*;
    use crate::runparts::{programs_with_claude, sessions_starting};
    use crate::storystart::StoryStart;

    #[test]
    fn an_open_own_task_offers_restart_merged_has_no_button_and_a_plain_claim_gives_back() {
        let db = |holder| {
            let conn = store::open(std::path::Path::new(":memory:")).unwrap();
            let claim = Claim {
                holder,
                at: "2026-11-19T14:02:00Z".into(),
            };
            keep::Keep::on(&conn)
                .note_put(claimed::NOTE, "ABC-101", &claim.note().to_string())
                .unwrap();
            conn
        };
        let row = json!({"key": "ABC-101", "mine": true, "category": "indeterminate"});
        let btn = |conn: &Db, prs: &TicketPrs| {
            crate::button::Button {
                conn,
                key: "ABC-101",
            }
            .of(
                &StateDir::new("/nowhere"),
                &row,
                Some("not_yours"),
                prs,
                crate::button::ButtonFlags::default(),
            )
        };
        let own_db = db(Holder::Own {
            by: "ORD-734".into(),
            why: "DBA".into(),
        });
        assert_eq!(
            btn(&own_db, &TicketPrs::default()),
            json!({"label": "Restart", "act": "start", "primary": false})
        );

        let merged_pic = Picture {
            mine: true,
            ticket: "ABC-101".parse().ok(),
            merged: true,
            closed: true,
            ..Picture::default()
        };
        keep::Keep::on(&own_db)
            .put_picture(
                PR,
                "orders#50",
                100,
                &serde_json::to_string(&merged_pic).unwrap(),
            )
            .unwrap();
        assert_eq!(btn(&own_db, &TicketPrs::read(&own_db)), Value::Null);

        let plain = btn(&db(Holder::Terminal), &TicketPrs::default());
        assert_eq!(plain["label"], "Claim");
        assert_eq!(plain["act"], "unclaim");
    }

    fn restart_env(name: &str, rows: &Value) -> (PathBuf, StateDir, Db, Registry) {
        let path = prw_types::fresh_dir(&format!("prw-restart-{name}"));
        let dir = StateDir::new(&path);
        std::fs::write(dir.config(), json!({"me": "me", "repos": []}).to_string()).unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        prw_pr::register(&mut reg);
        reg.add(table_of::<crate::step::Step>());
        Read::keep(&mut conn, Arc::new(rows.clone()));
        (path, dir, conn, reg)
    }

    fn press_restart(
        dir: &StateDir,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        starts: usize,
    ) -> Result<String, Error> {
        let parts = RunParts {
            sessions: sessions_starting(starts, || Ok(())),
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        let reg = Arc::new(reg.clone());
        let version = Some(prw_types::StateVersion::new(
            Ticket::of(conn, key).version(),
        ));
        let run = parts.run(dir, None);
        let said = StoryStart {
            run: &run,
            reg: &reg,
            now: 1_000_100,
        }
        .start_in(&Direct::on(conn), key, version, None);
        if starts > 0 {
            said.as_ref().unwrap_or_else(|why| panic!("{key}: {why}"));
        }
        said
    }

    #[test]
    fn restart_clears_own_task_claim_and_starts_without_ticking_steps() {
        let rows = json!({"rows": [
            {"key": "PRJ-41", "title": "Wait on sibling", "mine": true, "category": "new", "components": []}
        ]});
        let (path, dir, mut conn, reg) = restart_env("own-nothing", &rows);
        go(&mut conn, &reg, "PRJ-41", &["read", "plan"]);
        let work = dir.ticket_work_for("PRJ-41");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("plan.md"), "## Steps\n\n- You: Verify staging\n").unwrap();
        with_claims(&dir, 0, 0, |claims| {
            claims
                .own(
                    &reg,
                    &mut conn,
                    "PRJ-41",
                    "PRJ-41-plan",
                    "Held until sibling subtasks merge",
                    1_000_010,
                )
                .unwrap();
        });
        assert_eq!(Ticket::of(&conn, "PRJ-41").kept_state(), Some("not_yours"));
        assert!(Claims::own_task(&conn, "PRJ-41").is_some());

        let said = press_restart(&dir, &reg, &mut conn, "PRJ-41", 1).unwrap();
        assert!(said.contains("PRJ-41"), "{said}");
        assert_eq!(Claims::own_task(&conn, "PRJ-41"), None);
        assert_eq!(Claims::held(&conn, "PRJ-41"), None);
        assert_eq!(Ticket::of(&conn, "PRJ-41").kept_state(), Some("read"));
        let steps = crate::steps::Steps::of(&dir, &conn, "PRJ-41");
        assert!(!steps.done);
        assert!(steps.list.iter().all(|step| !step.ticked));

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn restart_clears_stale_done_subtask_and_starts_fresh_plan() {
        let rows = json!({"rows": [
            {"key": "PRJ-50", "title": "Parent story", "mine": true, "category": "new", "components": []},
            {"key": "PRJ-51", "title": "Stale subtask", "mine": true, "category": "new", "subtask": true, "parent": {"key": "PRJ-50"}, "components": []}
        ]});
        let (path, dir, mut conn, reg) = restart_env("stale-done", &rows);
        go(
            &mut conn,
            &reg,
            "PRJ-51",
            &["plan", "by_hand", "worked", "in_jira"],
        );
        assert_eq!(Ticket::of(&conn, "PRJ-51").kept_state(), Some("done"));

        let said = press_restart(&dir, &reg, &mut conn, "PRJ-51", 1).unwrap();
        assert!(said.contains("PRJ-51"), "{said}");
        assert_eq!(Ticket::of(&conn, "PRJ-51").kept_state(), Some("read"));

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn restart_on_own_task_with_open_pr_hands_pr_back_and_refuses_merged_pr() {
        let rows = json!({"rows": [
            {"key": "PRJ-61", "title": "Open PR own task", "mine": true, "category": "indeterminate", "components": []},
            {"key": "PRJ-62", "title": "Merged PR own task", "mine": true, "category": "indeterminate", "components": []}
        ]});
        let (path, dir, mut conn, reg) = restart_env("own-pr", &rows);
        go(&mut conn, &reg, "PRJ-61", &["read", "plan"]);
        let open_pic = Picture {
            mine: true,
            ticket: "PRJ-61".parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(
                PR,
                "orders#301",
                1_000_000,
                &serde_json::to_string(&open_pic).unwrap(),
            )
            .unwrap();
        with_claims(&dir, 0, 0, |claims| {
            claims
                .own(
                    &reg,
                    &mut conn,
                    "PRJ-61",
                    "PRJ-61-plan",
                    "Paused for sibling",
                    1_000_010,
                )
                .unwrap();
        });
        let said = press_restart(&dir, &reg, &mut conn, "PRJ-61", 0).unwrap();
        assert!(said.contains("#301"), "{said}");
        assert_eq!(Claims::own_task(&conn, "PRJ-61"), None);
        assert_eq!(Ticket::of(&conn, "PRJ-61").kept_state(), Some("pr"));

        go(&mut conn, &reg, "PRJ-62", &["read", "plan"]);
        let merged_pic = Picture {
            mine: true,
            ticket: "PRJ-62".parse().ok(),
            merged: true,
            closed: true,
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(
                PR,
                "orders#302",
                1_000_000,
                &serde_json::to_string(&merged_pic).unwrap(),
            )
            .unwrap();
        with_claims(&dir, 0, 0, |claims| {
            claims
                .own(
                    &reg,
                    &mut conn,
                    "PRJ-62",
                    "PRJ-62-local",
                    "Post-merge check",
                    1_000_010,
                )
                .unwrap();
        });
        let refused = press_restart(&dir, &reg, &mut conn, "PRJ-62", 0);
        assert!(refused.is_err(), "{refused:?}");
        assert!(Claims::own_task(&conn, "PRJ-62").is_some());

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

fn with_claims<R>(
    dir: &StateDir,
    ends: usize,
    messages: usize,
    run: impl FnOnce(&Claims<'_>) -> R,
) -> R {
    let mut sessions = MockSessions::new();
    sessions.expect_end().times(ends).returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let mut claude = MockProvider::new();
    claude
        .expect_message()
        .times(messages)
        .withf(|_, prompt, _| prompt.contains("ABC-101") && prompt.contains("claim-ticket"))
        .returning(|_, _, _| Ok("SENT".into()));
    let parts = RunParts {
        sessions,
        programs,
        claude,
        ..RunParts::new()
    };
    let claims = Claims {
        run: &parts.run(dir, None),
    };
    run(&claims)
}

fn env(name: &str, rows: &Value) -> (PathBuf, StateDir, Db, Registry) {
    let path = prw_types::fresh_dir(&format!("prw-claims-{name}"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    prw_pr::register(&mut reg);
    reg.add(table_of::<crate::step::Step>());
    Read::keep(&mut conn, Arc::new(rows.clone()));
    (path, dir, conn, reg)
}

fn go(conn: &mut Db, reg: &Registry, key: &str, events: &[&str]) {
    for event in events {
        Call {
            tbl: crate::flow::TABLE,
            key,
            event,
            by: match *event {
                "build_it" => "you",
                "in_jira" | "merged" => "check",
                _ => "session:S-build",
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, reg, 1_000_000)
        .unwrap();
    }
}

fn story_with_fixing_pr(name: &str, pr_state: &str) -> (PathBuf, StateDir, Db, Registry) {
    let rows = json!({"rows": [
        {"key": "PRJ-1", "mine": true, "components": []},
        {"key": "PRJ-2", "mine": true, "components": [], "parent": {"key": "PRJ-1"}},
        {"key": "PRJ-3", "mine": true, "components": [], "parent": {"key": "PRJ-1"}},
    ]});
    let (path, dir, mut conn, reg) = env(name, &rows);
    go(
        &mut conn,
        &reg,
        "PRJ-2",
        &[
            "plan",
            "written",
            "build_it",
            "test",
            "pr_opened",
            "merged",
            "delivered",
            "in_jira",
        ],
    );
    go(&mut conn, &reg, "PRJ-3", &["plan", "written", "build_it"]);
    let sid: prw_types::SessionId = "PRJ-3-build".parse().unwrap();
    let live = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-3"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &live, false).unwrap();
    let pic = Picture {
        mine: true,
        ticket: "PRJ-3".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#167",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why, owner_job) VALUES (?1, 'orders#167', ?2, 1, 1000000, 'app', 'finding', 'fix-1')",
        prw_store::store::params![PR, pr_state],
    )).unwrap();
    (path, dir, conn, reg)
}

#[test]
fn claim_stops_story_subtask_leaves_done_and_moves_fixing_pr() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("story", "fixing");

    with_claims(&dir, 1, 0, |claims| {
        claims
            .claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
            .unwrap();
    });
    assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
    assert_eq!(Ticket::of(&conn, "PRJ-2").kept_state(), Some("done"));
    assert_eq!(
        prw_store::door::Kept::read(&conn, PR, "orders#167")
            .unwrap()
            .unwrap()
            .state,
        "your_call"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn claim_that_cannot_read_the_sessions_keeps_no_claim_and_moves_nothing() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("unread-sessions", "fixing");
    let before = Ticket::of(&conn, "PRJ-3").kept_state().map(String::from);
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let claimed = with_claims(&dir, 0, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
    });

    assert!(claimed.is_err(), "{claimed:?}");
    assert_eq!(Claims::held(&conn, "PRJ-1"), None);
    assert_eq!(
        Ticket::of(&conn, "PRJ-3").kept_state().map(String::from),
        before
    );
    assert_eq!(
        prw_store::door::Kept::read(&conn, PR, "orders#167")
            .unwrap()
            .unwrap()
            .state,
        "fixing"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn build_session_live(conn: &Db) -> bool {
    Record::live(conn)
        .unwrap()
        .iter()
        .any(|one| one.id.as_str() == "PRJ-3-build")
}

#[test]
fn claim_that_cannot_read_a_prs_card_writes_nothing_and_a_later_claim_closes_the_build() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("unread-card-retry", "no_such_state");
    let before = Ticket::of(&conn, "PRJ-3").kept_state().map(String::from);

    let first = with_claims(&dir, 0, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
    });

    let said = first.unwrap_err().to_string();
    assert!(
        said.contains("orders#167") && said.contains("no_such_state"),
        "{said}"
    );
    assert_eq!(Claims::held(&conn, "PRJ-1"), None);
    assert_eq!(
        Ticket::of(&conn, "PRJ-3").kept_state().map(String::from),
        before
    );
    assert!(build_session_live(&conn));

    conn.write(|tx| {
        tx.exec(
            "UPDATE states SET state = 'fixing' WHERE tbl = ?1 AND key = 'orders#167'",
            prw_store::store::params![PR],
        )
    })
    .unwrap();
    let second = with_claims(&dir, 1, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_020)
    });

    assert!(second.is_ok(), "{second:?}");
    assert!(Claims::held(&conn, "PRJ-1").is_some());
    assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct ClaimOf<'a> {
    held: bool,
    step: Option<&'a str>,
    pr: &'a str,
}

fn assert_claim_of_the_story(conn: &Db, expected: &ClaimOf<'_>) {
    assert_eq!(Claims::held(conn, "PRJ-1").is_some(), expected.held);
    assert_eq!(Ticket::of(conn, "PRJ-3").kept_state(), expected.step);
    assert_eq!(pr_state(conn), expected.pr);
}

#[test]
fn claim_that_cannot_list_the_prs_keeps_nothing_and_a_later_claim_takes_them() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("unread-prs", "fixing");
    let before = Ticket::of(&conn, "PRJ-3").kept_state().map(String::from);
    TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();

    let first = with_claims(&dir, 0, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
    });

    let why = first.unwrap_err().to_string();
    assert!(why.contains("no such table"), "{why}");
    assert_claim_of_the_story(
        &conn,
        &ClaimOf {
            held: false,
            step: before.as_deref(),
            pr: "fixing",
        },
    );

    TestDb::rename_table(&dir.db(), "pictures_gone", "pictures").unwrap();
    with_claims(&dir, 1, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_020)
    })
    .unwrap();

    assert_claim_of_the_story(
        &conn,
        &ClaimOf {
            held: true,
            step: Some("not_yours"),
            pr: "your_call",
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn claim_that_cannot_read_the_kept_tickets_keeps_nothing() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("unread-tickets", "fixing");
    let before = Ticket::of(&conn, "PRJ-3").kept_state().map(String::from);
    conn.write(|tx| {
        tx.exec(
            "UPDATE serve SET value = x'00' WHERE name = ?1",
            prw_store::store::params![claimed::READ_VERSION],
        )
    })
    .unwrap();

    let claimed = with_claims(&dir, 0, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
    });

    assert!(claimed.is_err(), "{claimed:?}");
    assert_claim_of_the_story(
        &conn,
        &ClaimOf {
            held: false,
            step: before.as_deref(),
            pr: "fixing",
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn claim_whose_move_fails_keeps_no_claim() {
    let (path, dir, mut conn, reg) = story_with_fixing_pr("refused-move", "fixing");
    let before = Ticket::of(&conn, "PRJ-3").kept_state().map(String::from);
    prw_pr::autofix::FixOwner::set_taken(&conn, "orders#167", 1_000_000).unwrap();
    TestDb::refuse_deletes_of(&dir.db(), "serve", "%orders#167", "disk says no").unwrap();

    let claimed = with_claims(&dir, 0, 0, |claims| {
        claims.claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
    });

    let why = claimed.unwrap_err().to_string();
    assert!(why.contains("disk says no"), "{why}");
    assert_claim_of_the_story(
        &conn,
        &ClaimOf {
            held: false,
            step: before.as_deref(),
            pr: "fixing",
        },
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

const T0: i64 = 1_762_074_000;

fn ticket_of_a_running_session(name: &str) -> (PathBuf, StateDir, Db, Registry) {
    let t0 = T0;
    let rows = json!({"rows": [{"key": "ABC-101", "title": "Audit", "mine": true, "category": "indeterminate", "components": []}]});
    let (path, dir, mut conn, reg) = env(name, &rows);
    let claude_dir = path.join("claude");
    std::fs::create_dir_all(claude_dir.join("sessions")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);
    std::fs::write(
        claude_dir.join("sessions/ord-734.json"),
        json!({
            "pid": std::process::id(),
            "sessionId": "s-ord-734",
            "cwd": "/work/orders",
            "name": "ORD-734-orders",
            "status": "idle",
            "messagingSocketPath": path.join("ord-734.sock").display().to_string(),
            "startedAt": t0 * 1000,
            "updatedAt": (t0 + 5) * 1000
        })
        .to_string(),
    )
    .unwrap();
    go(&mut conn, &reg, "ABC-101", &["read", "plan"]);
    let pic = Picture {
        mine: true,
        ticket: "ABC-101".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#206", t0, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(prw_pr::autofix::HELD_BY, "orders#206", "ORD-734-orders")
        .unwrap();
    (path, dir, conn, reg)
}

#[test]
fn unclaim_and_reclaim_wire_pr_take_message_and_hold_restore() {
    let t0 = T0;
    let (path, dir, mut conn, reg) = ticket_of_a_running_session("take");

    with_claims(&dir, 0, 1, |claims| {
        claims
            .claim(
                &reg,
                &mut conn,
                "ABC-101",
                Holder::Session("ORD-734-orders".into()),
                t0,
            )
            .unwrap();
        let said = claims.unclaim(&reg, &mut conn, "ABC-101", t0 + 60).unwrap();
        assert!(said.contains("#206"), "{said}");
        assert!(keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::TAKEN, "ABC-101")
            .unwrap()
            .is_some());
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::HELD_BY, "orders#206")
                .unwrap(),
            None
        );
        assert_eq!(Ticket::of(&conn, "ABC-101").kept_state(), Some("pr"));

        claims
            .claim(
                &reg,
                &mut conn,
                "ABC-101",
                Holder::Session("ORD-734-orders".into()),
                t0 + 120,
            )
            .unwrap();
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "ABC-101")
                .unwrap(),
            None
        );
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn unclaim_that_cannot_read_the_sessions_keeps_the_claim_and_a_later_one_tells_the_session() {
    let (path, dir, mut conn, reg) = ticket_of_a_running_session("take-unread-sessions");
    with_claims(&dir, 0, 0, |claims| {
        let holder = Holder::Session("ORD-734-orders".into());
        claims
            .claim(&reg, &mut conn, "ABC-101", holder, T0)
            .unwrap();
    });
    let before = Ticket::of(&conn, "ABC-101").kept_state().map(String::from);
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let unread = with_claims(&dir, 0, 0, |claims| {
        claims.unclaim(&reg, &mut conn, "ABC-101", T0 + 60)
    });

    assert!(matches!(unread, Err(Error::Sessions(_))), "{unread:?}");
    assert!(Claims::held(&conn, "ABC-101").is_some());
    assert!(!taken(&conn, "ABC-101"));
    assert_eq!(
        Ticket::of(&conn, "ABC-101").kept_state().map(String::from),
        before
    );

    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions_gone", "sessions").unwrap();
    let read = with_claims(&dir, 0, 1, |claims| {
        claims.unclaim(&reg, &mut conn, "ABC-101", T0 + 120)
    });

    assert!(read.is_ok(), "{read:?}");
    assert_eq!(Claims::held(&conn, "ABC-101"), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn unclaim_of_a_terminals_claim_needs_no_sessions() {
    let (path, dir, mut conn, reg) = ticket_of_a_running_session("take-terminal");
    with_claims(&dir, 0, 0, |claims| {
        claims
            .claim(&reg, &mut conn, "ABC-101", Holder::Terminal, T0)
            .unwrap();
    });
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();

    let said = with_claims(&dir, 0, 0, |claims| {
        claims.unclaim(&reg, &mut conn, "ABC-101", T0 + 60)
    });

    assert!(said.is_ok(), "{said:?}");
    assert_eq!(Claims::held(&conn, "ABC-101"), None);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn yield_refuses_a_story_from_the_kept_read_and_takes_a_lone_ticket() {
    let rows = json!({"rows": [
        {"key": "PRJ-1", "mine": true, "components": []},
        {"key": "PRJ-2", "mine": false, "components": [], "parent": {"key": "PRJ-1"}},
        {"key": "PRJ-5", "mine": true, "components": []},
    ]});
    let (path, dir, mut conn, reg) = env("yield-story", &rows);

    let story = with_claims(&dir, 0, 0, |claims| {
        claims.own(
            &reg,
            &mut conn,
            "PRJ-1",
            "local",
            "Sign the form",
            1_000_000,
        )
    });
    assert!(
        matches!(&story, Err(Error::Refused(why)) if why == "yield takes a subtask or a lone ticket"),
        "{story:?}"
    );
    assert_eq!(Claims::held(&conn, "PRJ-1"), None);

    let lone = with_claims(&dir, 0, 0, |claims| {
        claims.own(
            &reg,
            &mut conn,
            "PRJ-5",
            "local",
            "Sign the form",
            1_000_000,
        )
    });
    assert!(lone.is_ok(), "{lone:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_ticket_given_back_while_its_session_waits_at_a_prompt_owes_it_the_word_to_go_on() {
    let rows = json!({"rows": [{"key": "PRJ-1", "mine": true, "components": []}]});
    let (path, dir, mut conn, reg) = env("back-at-a-prompt", &rows);
    go(&mut conn, &reg, "PRJ-1", &["plan"]);
    with_claims(&dir, 0, 0, |claims| {
        claims
            .claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
            .unwrap();
    });
    let sid: prw_types::SessionId = "PRJ-1-plan".parse().unwrap();
    let waiting = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &waiting, false).unwrap();
    conn.write(|tx| tx.exec("UPDATE sessions SET state = 'waits_for_approval'", []))
        .unwrap();

    with_claims(&dir, 0, 0, |claims| {
        claims.unclaim(&reg, &mut conn, "PRJ-1", 1_000_060).unwrap()
    });

    assert_eq!(Ticket::of(&conn, "PRJ-1").kept_state(), Some("plan"));
    assert!(keep::Keep::on(&conn)
        .note_get("owes-plan-again", "PRJ-1")
        .unwrap()
        .is_some());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

const BROKEN: &str = "{";

fn put_note(conn: &Db, key: &str, text: &str) {
    keep::Keep::on(conn)
        .note_put(claimed::NOTE, key, text)
        .unwrap();
}

fn note_of(conn: &Db, key: &str) -> Option<String> {
    keep::Keep::on(conn).note_get(claimed::NOTE, key).unwrap()
}

fn claimed_story(name: &str) -> (PathBuf, StateDir, Db, Registry) {
    let (path, dir, mut conn, reg) = story_with_fixing_pr(name, "fixing");
    with_claims(&dir, 1, 0, |claims| {
        claims
            .claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_010)
            .unwrap();
    });
    assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
    (path, dir, conn, reg)
}

fn taken(conn: &Db, key: &str) -> bool {
    keep::Keep::on(conn)
        .note_get(prw_pr::autofix::TAKEN, key)
        .unwrap()
        .is_some()
}

fn pr_state(conn: &Db) -> String {
    prw_store::door::Kept::read(conn, PR, "orders#167")
        .unwrap()
        .unwrap()
        .state
}

#[test]
fn unclaim_frees_a_ticket_whose_claim_cannot_be_read_as_it_frees_a_terminals() {
    let freed = |name: &str, broken: bool| {
        let (path, dir, mut conn, reg) = claimed_story(name);
        if broken {
            put_note(&conn, "PRJ-1", BROKEN);
        }
        let said = with_claims(&dir, 0, 0, |claims| {
            claims.unclaim(&reg, &mut conn, "PRJ-1", 1_000_060).unwrap()
        });
        assert_eq!(said, "PRJ-1: given back. PR Watch looks after #167.");
        assert_eq!(note_of(&conn, "PRJ-1"), None);
        assert_eq!(Claims::held(&conn, "PRJ-1"), None);
        assert_eq!(Claims::held(&conn, "PRJ-3"), None);
        assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("pr"));
        assert_eq!(Ticket::of(&conn, "PRJ-2").kept_state(), Some("done"));
        assert!(taken(&conn, "PRJ-1") && taken(&conn, "orders#167"));
        let pr = pr_state(&conn);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        pr
    };
    assert_eq!(freed("free-broken", true), freed("free-terminal", false));
}

#[test]
fn a_release_of_a_claim_that_cannot_be_read_takes_no_pr() {
    let (path, dir, mut conn, reg) = claimed_story("release-broken");
    put_note(&conn, "PRJ-1", BROKEN);

    with_claims(&dir, 0, 0, |claims| {
        claims.release_in(
            &Direct::on(&mut conn),
            &Arc::new(reg.clone()),
            "PRJ-1",
            1_000_060,
        )
    })
    .unwrap();

    assert_eq!(note_of(&conn, "PRJ-1"), None);
    assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("pr"));
    assert!(!taken(&conn, "PRJ-1"));
    assert!(!taken(&conn, "orders#167"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct ClaimedMeanwhile<'a> {
    lane: Direct<'a>,
    note: String,
}

impl Lane for ClaimedMeanwhile<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.lane.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let note = self.note.clone();
        self.lane.write(move |conn| {
            put_note(conn, "PRJ-1", &note);
            job(conn)
        })
    }
}

#[test]
fn a_claim_made_while_a_broken_one_is_freed_is_kept() {
    let (path, dir, mut conn, reg) = claimed_story("claimed-meanwhile");
    put_note(&conn, "PRJ-1", BROKEN);
    let newer = Claim {
        holder: Holder::Session("ORD-734-orders".into()),
        at: "2026-12-22T09:00:00Z".into(),
    }
    .note()
    .to_string();

    let said = with_claims(&dir, 0, 0, |claims| {
        let lane = ClaimedMeanwhile {
            lane: Direct::on(&mut conn),
            note: newer.clone(),
        };
        claims.unclaim_in(&lane, &Arc::new(reg.clone()), "PRJ-1", 1_000_060)
    });

    assert!(matches!(said, Err(Error::Stale)), "{said:?}");
    assert_eq!(note_of(&conn, "PRJ-1"), Some(newer));
    assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn unclaim_that_cannot_read_the_database_answers_an_error() {
    let (path, dir, mut conn, reg) = claimed_story("unclaim-unread");
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "serve", "serve_gone").unwrap();

    let said = with_claims(&dir, 0, 0, |claims| {
        claims.unclaim(&reg, &mut conn, "PRJ-1", 1_000_060)
    });

    let why = said.unwrap_err().to_string();
    assert!(why.contains("no such table"), "{why}");
    prw_store::testhelp::TestDb::rename_table(&dir.db(), "serve_gone", "serve").unwrap();
    assert!(note_of(&conn, "PRJ-1").is_some());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn yield_and_session_claim_mark_caller_done_without_self_killing_and_close_other_sessions() {
    use prw_sessions::event::Event;
    use prw_sessions::view::View;
    use prw_sessions::Standing;
    use std::collections::HashSet;
    use std::sync::Mutex;

    let rows = json!({"rows": [
        {"key": "PRJ-5", "mine": true, "components": []},
        {"key": "PRJ-6", "mine": true, "components": []},
    ]});
    let (path, dir, mut conn, reg) = env("caller-clean-close", &rows);
    go(&mut conn, &reg, "PRJ-5", &["plan", "by_hand"]);
    go(&mut conn, &reg, "PRJ-6", &["read", "plan"]);

    let yield_caller: prw_types::SessionId = "PRJ-5-local".parse().unwrap();
    let yield_other: prw_types::SessionId = "PRJ-5-build".parse().unwrap();
    let claim_caller: prw_types::SessionId = "PRJ-6-plan".parse().unwrap();
    let claim_other: prw_types::SessionId = "PRJ-6-local".parse().unwrap();
    for (id, kind, key) in [
        (&yield_caller, Kind::Local, "PRJ-5"),
        (&yield_other, Kind::Build, "PRJ-5"),
        (&claim_caller, Kind::Plan, "PRJ-6"),
        (&claim_other, Kind::Local, "PRJ-6"),
    ] {
        let rec = Record {
            kind,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(id.clone()),
            since: 1_000_001,
            began: 1_000_001,
            ..Record::new(id.clone())
        };
        assert!(matches!(
            Record::claim(&mut conn, &rec, false).unwrap(),
            prw_sessions::record::Claim::Placed(_)
        ));
    }

    let running = Arc::new(Mutex::new(HashSet::from([
        yield_caller.to_string(),
        yield_other.to_string(),
        claim_caller.to_string(),
        claim_other.to_string(),
    ])));
    let mut parts = RunParts::new();
    let r_list = Arc::clone(&running);
    parts.sessions.expect_list().returning(move || {
        r_list
            .lock()
            .unwrap()
            .iter()
            .map(|id| json!({"id": id}))
            .collect()
    });
    let r_info = Arc::clone(&running);
    parts.sessions.expect_info().returning(move |id| {
        if r_info.lock().unwrap().contains(id.as_str()) {
            Ok(json!({"id": id.as_str()}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    let r_end = Arc::clone(&running);
    parts.sessions.expect_end().returning(move |id| {
        r_end.lock().unwrap().remove(id.as_str());
        Ok(())
    });
    parts.programs.expect_find().returning(|_| None);
    parts
        .programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let run = parts.run(&dir, None);
    let claims = Claims { run: &run };

    claims
        .own(
            &reg,
            &mut conn,
            "PRJ-5",
            yield_caller.as_str(),
            "Needs DBA approval",
            1_000_020,
        )
        .unwrap();
    claims
        .claim(
            &reg,
            &mut conn,
            "PRJ-6",
            Holder::Session(claim_caller.to_string()),
            1_000_020,
        )
        .unwrap();

    for other in [&yield_other, &claim_other] {
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(other.as_str())
                .unwrap(),
            Standing::NotRunning,
            "{other} must be closed immediately"
        );
        assert_eq!(Record::get(&conn, other).unwrap().unwrap().state, "ended");
    }
    for caller in [&yield_caller, &claim_caller] {
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(caller.as_str())
                .unwrap(),
            Standing::Ours,
            "{caller} must stay owned until its turn stops"
        );
        let kept = Record::get(&conn, caller).unwrap().unwrap();
        assert_ne!(kept.state, "ended");
        assert!(kept.done_since(&conn).unwrap());

        Event::of(&dir, &parts.sessions, &parts.programs, caller.as_str())
            .apply("stop", "{}")
            .unwrap();
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(caller.as_str())
                .unwrap(),
            Standing::NotRunning
        );
        assert_eq!(Record::get(&conn, caller).unwrap().unwrap().state, "ended");
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn claiming_or_yielding_local_and_finishing_tickets_closes_their_live_sessions() {
    let rows = json!({"rows": [
        {"key": "PRJ-7", "mine": true, "components": []},
        {"key": "PRJ-8", "mine": true, "components": []},
    ]});
    let (path, dir, mut conn, reg) = env("local-finishing-close", &rows);
    go(&mut conn, &reg, "PRJ-7", &["plan", "by_hand"]);
    go(
        &mut conn,
        &reg,
        "PRJ-8",
        &["plan", "written", "build_it", "test", "pr_opened", "merged"],
    );
    assert_eq!(Ticket::of(&conn, "PRJ-7").kept_state(), Some("local"));
    assert_eq!(Ticket::of(&conn, "PRJ-8").kept_state(), Some("finishing"));

    let local_sid: prw_types::SessionId = "PRJ-7-local".parse().unwrap();
    let finishing_sid: prw_types::SessionId = "PRJ-8-build".parse().unwrap();
    for (id, kind, key) in [
        (&local_sid, Kind::Local, "PRJ-7"),
        (&finishing_sid, Kind::Build, "PRJ-8"),
    ] {
        let rec = Record {
            kind,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(id.clone()),
            since: 1_000_001,
            began: 1_000_001,
            ..Record::new(id.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
    }

    with_claims(&dir, 2, 0, |claims| {
        claims
            .own(
                &reg,
                &mut conn,
                "PRJ-7",
                "a terminal",
                "Sign by hand",
                1_000_020,
            )
            .unwrap();
        claims
            .claim(&reg, &mut conn, "PRJ-8", Holder::Terminal, 1_000_020)
            .unwrap();
    });

    assert_eq!(
        Record::get(&conn, &local_sid).unwrap().unwrap().state,
        "ended"
    );
    assert_eq!(
        Record::get(&conn, &finishing_sid).unwrap().unwrap().state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
