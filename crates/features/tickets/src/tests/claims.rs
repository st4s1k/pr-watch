use super::*;
use crate::mysession;
use prw_core::session::Kind;
use prw_types::statedir::StateDir;
use serde_json::json;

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

    fn claim(by: Option<&str>, own: Option<&str>) -> Vec<(TicketKey, Claim)> {
        let mut note = json!({"at": "2026-11-19T14:02:00Z"});
        if let Some(by) = by {
            note["by"] = json!(by);
        }
        if let Some(why) = own {
            note["own"] = json!(why);
        }
        vec![("ABC-101".parse().unwrap(), Claim::read(&note))]
    }

    fn listed(claims: &[(TicketKey, Claim)], records: &[Record], running: &[String]) -> String {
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
            &["ABC-101-orders".to_string()],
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
        assert!(said.contains("  Start in my session  "), "{said}");
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_tool_with_no_session_says_no_session_not_ended() {
        let said = listed(&claim(Some("the board"), None), &[], &[]);
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_terminal_says_no_session() {
        let said = listed(&claim(None, None), &[], &[]);
        assert_eq!(
            said,
            "ABC-101  a terminal  since Thu 19 Nov 14:02  no session\n"
        );
    }

    #[test]
    fn a_yielded_claim_says_its_reason() {
        let said = listed(
            &claim(Some("a terminal"), Some("the migration needs a DBA")),
            &[],
            &[],
        );
        assert!(
            said.ends_with("  yielded: the migration needs a DBA\n"),
            "{said}"
        );
        assert!(!said.replace("yielded", "").contains("own"), "{said}");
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
    use prw_store::store;

    fn kept_as(holder: Holder) -> Db {
        let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
        let claim = Claim {
            holder,
            at: "2026-11-19T14:02:00Z".into(),
        };
        keep::Keep::on(&conn)
            .note_put(claimed::NOTE, "ABC-101", &claim.note().to_string())
            .expect("the claim");
        conn
    }

    #[test]
    fn an_own_task_has_no_button_and_a_plain_claim_gives_back() {
        let own = kept_as(Holder::Own {
            by: "ORD-734-orders".into(),
            why: "needs a DBA".into(),
        });
        let row = json!({"key": "ABC-101", "mine": true, "category": "indeterminate"});
        let button = |conn: &Db| {
            crate::button::Button {
                conn,
                key: "ABC-101",
            }
            .of(
                &StateDir::new("/nowhere"),
                &row,
                Some("not_yours"),
                &TicketPrs::default(),
                crate::button::ButtonFlags::default(),
            )
        };
        assert_eq!(button(&own), serde_json::Value::Null);
        let plain = kept_as(Holder::Terminal);
        assert_ne!(button(&plain), serde_json::Value::Null);
    }
}

mod siblings {
    use super::*;
    use mockall::predicate::eq;
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::session::ClientError;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use serde_json::json;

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

    fn row(key: &str, parent: Option<&str>) -> serde_json::Value {
        json!({"key": key, "mine": true, "components": [], "parent": {"key": parent}})
    }

    fn world() -> (std::path::PathBuf, StateDir, Db, Registry) {
        let path = std::env::temp_dir().join(format!("prw-claims-sib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        Read::keep(
            &mut conn,
            &json!({"rows": [row("API-8143", None), row("API-8168", Some("API-8143")), row("API-8170", Some("API-8143"))]}),
        );
        go(
            &mut conn,
            &reg,
            "API-8168",
            &["plan", "written", "build_it"],
        );
        go(
            &mut conn,
            &reg,
            "API-8170",
            &["plan", "written", "build_it", "test"],
        );
        (path.clone(), StateDir::new(path), conn, reg)
    }

    #[test]
    fn a_claim_on_one_subtask_leaves_its_sibling_at_its_step() {
        let (path, state_dir, mut conn, reg) = world();
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &state_dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        }
        .claim(&reg, &mut conn, "API-8168", Holder::Terminal, 1_000_000)
        .unwrap();
        assert_eq!(Ticket::of(&conn, "API-8170").kept_state(), Some("test"));
        assert!(Claims::held(&conn, "API-8170").is_none());
        assert_eq!(
            Ticket::of(&conn, "API-8168").kept_state(),
            Some("not_yours")
        );
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_on_the_story_moves_its_own_subtasks() {
        let (path, state_dir, mut conn, reg) = world();
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &state_dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        }
        .claim(&reg, &mut conn, "API-8143", Holder::Terminal, 1_000_000)
        .unwrap();
        for key in ["API-8168", "API-8170"] {
            assert_eq!(
                Ticket::of(&conn, key).kept_state(),
                Some("not_yours"),
                "{key}"
            );
        }
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_on_a_story_moves_its_build_subtask_and_leaves_its_done_subtask_as_it_is() {
        let path = std::env::temp_dir().join(format!("prw-claims-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        Read::keep(
            &mut conn,
            &json!({"rows": [row("PRJ-1", None), row("PRJ-2", Some("PRJ-1")), row("PRJ-3", Some("PRJ-1"))]}),
        );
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
        let done_before = prw_store::door::Kept::read(&conn, crate::flow::TABLE, "PRJ-2")
            .unwrap()
            .unwrap();
        assert_eq!(done_before.state, "done");

        let mut sessions = MockSessions::new();
        let sid: prw_types::SessionId = "PRJ-3-build".parse().unwrap();
        sessions
            .expect_end()
            .times(1)
            .with(eq(sid))
            .returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));

        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &state_dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        }
        .claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_000)
        .unwrap();

        assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
        assert_eq!(
            Record::get(&conn, &"PRJ-3-build".parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        let done_after = prw_store::door::Kept::read(&conn, crate::flow::TABLE, "PRJ-2")
            .unwrap()
            .unwrap();
        assert_eq!(done_after.state, done_before.state);
        assert_eq!(done_after.version, done_before.version);
        assert!(!done_after.parked);
        let refused: i64 = conn
            .rx()
            .query_row("SELECT count(*) FROM moves WHERE refused = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(refused, 0);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_moves_a_card_out_of_fixing_when_its_fix_session_is_gone() {
        let path = std::env::temp_dir().join(format!("prw-claims-fix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        reg.add(prw_pr::pr::table());
        let picture = prw_pr::picture::Picture {
            mine: true,
            ticket: "ORD-5".parse().ok(),
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                "orders#167",
                1_000_000,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        conn.write(|tx| tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why, owner_job) VALUES (?1, ?2, 'fixing', 1, 1000000, 'app', 'finding', 'fix-1')",
            prw_store::store::params![prw_pr::engine::PR, "orders#167"],
        ))
        .unwrap();

        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &state_dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        }
        .claim(&reg, &mut conn, "ORD-5", Holder::Terminal, 1_000_010)
        .unwrap();

        let kept = prw_store::door::Kept::read(&conn, prw_pr::engine::PR, "orders#167")
            .unwrap()
            .unwrap();
        assert_eq!(kept.state, "your_call");
        assert!(kept.why.contains("you claimed ORD-5"), "{}", kept.why);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

mod own_and_give_back {
    use std::path::PathBuf;

    use mockall::predicate::eq;
    use prw_core::cli::provider::MockProvider;
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;
    use prw_store::door::{Call, Kept};
    use prw_store::store;
    use serde_json::{json, Value};

    use super::*;
    use crate::flow::TABLE;
    use crate::work::Work;

    const T0: i64 = 1_762_074_000;

    fn env(name: &str, rows: &Value) -> (PathBuf, StateDir, Db, Registry) {
        let path =
            std::env::temp_dir().join(format!("prw-claims-gb-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({
                "me": "me",
                "repos": [{"repo": "acme/orders", "name": "orders"}]
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        Read::keep(&mut conn, rows);
        (path, dir, conn, reg)
    }

    fn plan_ticket(conn: &mut Db, reg: &Registry, key: &str) {
        for (event, by) in [("read", "you"), ("plan", "session:p")] {
            Call {
                tbl: TABLE,
                key,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(conn, reg, T0)
            .unwrap();
        }
    }

    fn put_pr(conn: &Db, pr_key: &str, ticket: &str, mine: bool, author: &str, merged: bool) {
        let picture = Picture {
            mine,
            author: author.into(),
            ticket: ticket.parse().ok(),
            merged,
            closed: merged,
            ..Picture::default()
        };
        keep::Keep::on(conn)
            .put_picture(PR, pr_key, T0, &serde_json::to_string(&picture).unwrap())
            .unwrap();
    }

    #[test]
    fn own_hands_a_ticket_back_ends_its_session_and_keeps_it_from_plan() {
        let rows = json!({
            "rows": [{
                "key": "PRJ-2121",
                "title": "Add the gift flag to orders",
                "mine": true,
                "category": "indeterminate",
                "components": []
            }]
        });
        let (path, dir, mut conn, reg) = env("own-end", &rows);
        plan_ticket(&mut conn, &reg, "PRJ-2121");
        let live_id: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
        let live = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("PRJ-2121"),
            host: Some(live_id.clone()),
            ..Record::new(live_id)
        };
        Record::claim(&mut conn, &live, false).unwrap();

        let mut sessions = MockSessions::new();
        let sid: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
        sessions
            .expect_end()
            .times(1)
            .with(eq(sid))
            .returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };

        let said = claims
            .own(
                &reg,
                &mut conn,
                "PRJ-2121",
                "PRJ-2121-orders-plan",
                "staging walk, by hand",
                T0 + 60,
            )
            .unwrap();
        assert!(said.contains("your own task"), "{said}");
        assert_eq!(
            Claims::own_task(&conn, "PRJ-2121").as_deref(),
            Some("staging walk, by hand")
        );
        assert_eq!(
            Ticket::of(&conn, "PRJ-2121").kept_state(),
            Some("not_yours")
        );
        assert_eq!(
            Record::get(&conn, &"PRJ-2121-orders-plan".parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        let again = claims
            .own(&reg, &mut conn, "PRJ-2121", "other", "again", T0 + 120)
            .unwrap();
        assert!(again.contains("claimed already"), "{again}");

        let run = TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        };
        let refused = run
            .start_by(
                &reg,
                &mut conn,
                "PRJ-2121",
                &Value::Null,
                prw_core::table::Who::You,
                T0 + 180,
            )
            .unwrap_err();
        assert!(refused.to_string().contains("not yours"), "{refused}");

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn own_on_a_subtask_works_and_on_a_story_is_refused() {
        let rows = json!({
            "rows": [
                {"key": "PRJ-1", "title": "The story", "mine": true, "category": "indeterminate", "components": []},
                {"key": "PRJ-3", "title": "The sub", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-1"}}
            ]
        });
        let (path, dir, mut conn, reg) = env("own-story", &rows);
        plan_ticket(&mut conn, &reg, "PRJ-3");
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };

        let bad_key = claims
            .own(&reg, &mut conn, "nonsense", "s", "x", T0)
            .unwrap_err();
        assert!(matches!(bad_key, Error::NoJiraKey(_)));

        let empty = claims
            .own(&reg, &mut conn, "PRJ-3", "s", "  ", T0)
            .unwrap_err();
        assert!(
            empty.to_string().contains("yield needs the reason"),
            "{empty}"
        );

        let story = claims
            .own(&reg, &mut conn, "PRJ-1", "s", "x", T0)
            .unwrap_err();
        assert!(
            story
                .to_string()
                .contains("yield takes a subtask or a lone ticket"),
            "{story}"
        );
        assert!(Claims::own_task(&conn, "PRJ-3").is_none());

        claims.own(&reg, &mut conn, "PRJ-3", "s", "x", T0).unwrap();
        assert_eq!(Claims::own_task(&conn, "PRJ-3").as_deref(), Some("x"));
        assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn an_unclaim_with_a_teammates_pr_refuses_and_the_claim_stays() {
        let rows = json!({
            "rows": [{"key": "PRJ-2121", "title": "Fix", "mine": true, "category": "indeterminate", "components": []}]
        });
        let (path, dir, mut conn, reg) = env("unclaim-teammate", &rows);
        plan_ticket(&mut conn, &reg, "PRJ-2121");
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };
        claims
            .claim(
                &reg,
                &mut conn,
                "PRJ-2121",
                Holder::Tool("the board".into()),
                T0,
            )
            .unwrap();
        put_pr(&conn, "orders#40", "PRJ-2121", false, "ana", false);

        let refused = claims
            .unclaim(&reg, &mut conn, "PRJ-2121", T0 + 60)
            .unwrap_err();
        assert!(refused.to_string().contains("PR #40 by ana"), "{refused}");
        assert!(Claims::held(&conn, "PRJ-2121").is_some());
        assert_eq!(
            Ticket::of(&conn, "PRJ-2121").kept_state(),
            Some("not_yours")
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn giving_back_a_ticket_with_your_own_pr_goes_to_pr_open_and_starts_no_plan() {
        let rows = json!({
            "rows": [{"key": "PRJ-2121", "title": "Fix", "mine": true, "category": "indeterminate", "components": []}]
        });
        let (path, dir, mut conn, reg) = env("giveback-pr", &rows);
        plan_ticket(&mut conn, &reg, "PRJ-2121");
        let mut sessions = MockSessions::new();
        sessions.expect_start().times(0);
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };
        claims
            .claim(
                &reg,
                &mut conn,
                "PRJ-2121",
                Holder::Tool("the board".into()),
                T0,
            )
            .unwrap();
        put_pr(&conn, "orders#138", "PRJ-2121", true, "me", false);

        let gave = claims
            .unclaim(&reg, &mut conn, "PRJ-2121", T0 + 60)
            .unwrap();
        assert!(
            gave.contains("given back") && gave.contains("#138"),
            "{gave}"
        );
        let state = Kept::read(&conn, TABLE, "PRJ-2121").unwrap().unwrap();
        assert_eq!(state.state, "pr");
        let by: String = conn
            .rx().query_row(
                "SELECT by FROM moves WHERE tbl = ?1 AND key = ?2 AND event = 'pr_opened' AND refused = 0",
                prw_store::store::params![TABLE, "PRJ-2121"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(by, "you");
        assert!(Claims::held(&conn, "PRJ-2121").is_none());

        let again = claims
            .unclaim(&reg, &mut conn, "PRJ-2121", T0 + 120)
            .unwrap();
        assert!(again.contains("nobody claimed it"), "{again}");

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claimed_ticket_whose_only_pr_merged_refuses_give_back_and_stays_not_yours() {
        let rows = json!({
            "rows": [{"key": "PRJ-2121", "title": "Fix", "mine": true, "category": "indeterminate", "components": []}]
        });
        let (path, dir, mut conn, reg) = env("giveback-merged", &rows);
        plan_ticket(&mut conn, &reg, "PRJ-2121");
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };
        claims
            .claim(
                &reg,
                &mut conn,
                "PRJ-2121",
                Holder::Tool("the board".into()),
                T0,
            )
            .unwrap();
        put_pr(&conn, "orders#138", "PRJ-2121", true, "me", true);

        let refused = claims
            .unclaim(&reg, &mut conn, "PRJ-2121", T0 + 60)
            .unwrap_err();
        assert!(
            refused.to_string().contains("until Jira shows Done"),
            "{refused}"
        );
        assert!(Claims::held(&conn, "PRJ-2121").is_some());
        assert_eq!(
            Ticket::of(&conn, "PRJ-2121").kept_state(),
            Some("not_yours")
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn giving_back_a_ticket_with_no_pr_goes_to_plan_and_starts_fresh_without_conversation() {
        let rows = json!({
            "rows": [{"key": "PRJ-2121", "title": "Add the gift flag to orders", "mine": true, "category": "indeterminate", "components": []}]
        });
        let (path, dir, mut conn, reg) = env("giveback-plan", &rows);
        let folder = path.join("checkout");
        std::fs::create_dir_all(&folder).unwrap();
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        plan_ticket(&mut conn, &reg, "PRJ-2121");
        Work {
            repo: "orders".into(),
            folder: folder.display().to_string(),
            branch: String::new(),
        }
        .keep(&mut conn, "PRJ-2121")
        .unwrap();
        let ended_id: prw_types::SessionId = "PRJ-2121-orders-plan".parse().unwrap();
        let ended = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("PRJ-2121"),
            host: Some(ended_id.clone()),
            folder: folder.display().to_string(),
            conversation: "claude-plan-2121".parse().ok(),
            state: "ended".into(),
            ..Record::new(ended_id)
        };
        Record::claim(&mut conn, &ended, false).unwrap();
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = ?1",
                ["PRJ-2121-orders-plan"],
            )
        })
        .unwrap();

        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _job, _setup, command| {
                id.as_str() == "PRJ-2121-orders-plan"
                    && !command.iter().any(|arg| arg == "--resume")
                    && command.iter().any(|arg| arg == "--session-id")
                    && command
                        .iter()
                        .any(|arg| arg.contains("is already at Planning"))
            })
            .returning(|_, _, _, _| Ok(()));
        let mut programs = MockPrograms::new();
        programs
            .expect_find()
            .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let git = MockGit::new();
        let branches = MockGitHost::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: Some(&git),
                branches: Some(&branches),
                reads: None,
            },
        };
        claims
            .claim(
                &reg,
                &mut conn,
                "PRJ-2121",
                Holder::Tool("the board".into()),
                T0,
            )
            .unwrap();
        assert_eq!(
            Ticket::of(&conn, "PRJ-2121").kept_state(),
            Some("not_yours")
        );

        let gave = claims
            .unclaim(&reg, &mut conn, "PRJ-2121", T0 + 60)
            .unwrap();
        assert!(gave.contains("let go"), "{gave}");
        assert_eq!(Ticket::of(&conn, "PRJ-2121").kept_state(), Some("plan"));
        assert!(Claims::held(&conn, "PRJ-2121").is_none());

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn claim_take_ends_hold_messages_session_and_reclaim_restores_it() {
        let rows = json!({
            "rows": [{
                "key": "ABC-101",
                "title": "Audit log for price changes",
                "mine": true,
                "category": "indeterminate",
                "components": []
            }]
        });
        let (path, dir, mut conn, reg) = env("claim-take", &rows);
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
                "startedAt": T0 * 1000,
                "updatedAt": (T0 + 5) * 1000
            })
            .to_string(),
        )
        .unwrap();

        plan_ticket(&mut conn, &reg, "ABC-101");
        put_pr(&conn, "orders#206", "ABC-101", true, "me", false);
        keep::Keep::on(&conn)
            .note_put(prw_pr::autofix::HELD_BY, "orders#206", "ORD-734-orders")
            .unwrap();

        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions.expect_end().returning(|_| Ok(()));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let mut claude = MockProvider::new();
        claude
            .expect_message()
            .times(1)
            .withf(|_, prompt, _| {
                prompt.contains("ABC-101")
                    && prompt.contains("#206")
                    && prompt.contains("ticket-workflow claim-ticket ABC-101")
            })
            .returning(|_, _, _| Ok("SENT".into()));
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };

        claims
            .claim(
                &reg,
                &mut conn,
                "ABC-101",
                Holder::Session("ORD-734-orders".into()),
                T0,
            )
            .unwrap();
        let abc_101: TicketKey = "ABC-101".parse().unwrap();
        assert!(prw_sessions::owner::Owner::of(
            "orders#206",
            Some(&abc_101),
            "ABC-101-branch",
            None
        )
        .held(&conn, &dir)
        .is_some());

        let result = claims.unclaim(&reg, &mut conn, "ABC-101", T0 + 60).unwrap();
        assert!(result.contains("#206"), "{result}");
        assert!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "ABC-101")
                .unwrap()
                .is_some(),
            "ticket has TAKEN note"
        );
        assert!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "orders#206")
                .unwrap()
                .is_some(),
            "open PR has TAKEN note"
        );
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::HELD_BY, "orders#206")
                .unwrap(),
            None,
            "open PR HELD_BY cleared"
        );
        assert_eq!(
            prw_pr::autofix::FixOwner::of(&conn, true).waits_on("orders#206", "behind_main", T0),
            None,
            "waits_on stops holding behind_main at once"
        );
        assert_eq!(
            prw_sessions::owner::Owner::of("orders#206", Some(&abc_101), "ABC-101-branch", None)
                .held(&conn, &dir),
            None,
            "hold stops counting the old session at once"
        );

        let plan_id: prw_types::SessionId = "ABC-101-orders-plan".parse().unwrap();
        let plan_session = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("ABC-101"),
            host: Some(plan_id.clone()),
            state: "working".into(),
            ..Record::new(plan_id)
        };
        Record::claim(&mut conn, &plan_session, false).unwrap();

        claims
            .claim(
                &reg,
                &mut conn,
                "ABC-101",
                Holder::Session("ORD-734-orders".into()),
                T0 + 120,
            )
            .unwrap();
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "ABC-101")
                .unwrap(),
            None,
            "re-claiming clears ticket TAKEN"
        );
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "orders#206")
                .unwrap(),
            None,
            "re-claiming clears PR TAKEN"
        );
        assert!(
            prw_sessions::owner::Owner::of("orders#206", Some(&abc_101), "ABC-101-branch", None)
                .held(&conn, &dir)
                .is_some(),
            "re-claiming restores the hold"
        );
        assert_eq!(
            Record::get(&conn, &"ABC-101-orders-plan".parse().unwrap())
                .unwrap()
                .map(|r| r.state),
            Some("ended".into()),
            "re-claiming stops PR Watch's session"
        );

        let mut fail_claude = MockProvider::new();
        fail_claude
            .expect_message()
            .times(1)
            .returning(|_, _, _| Err(prw_core::process::Failed::Said("closed".into())));
        let claims_fail = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &fail_claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };
        claims_fail
            .unclaim(&reg, &mut conn, "ABC-101", T0 + 180)
            .unwrap();
        assert!(Claims::held(&conn, "ABC-101").is_none());
        assert!(keep::Keep::on(&conn)
            .note_get(prw_pr::autofix::TAKEN, "ABC-101")
            .unwrap()
            .is_some());

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn claim_messages_a_start_in_my_session_holder() {
        let rows = json!({
            "rows": [{
                "key": "ABC-101",
                "title": "Audit log for price changes",
                "mine": true,
                "category": "indeterminate",
                "components": []
            }]
        });
        let (path, dir, mut conn, reg) = env("claim-mine-msg", &rows);
        let claude_dir = path.join("claude");
        std::fs::create_dir_all(claude_dir.join("sessions")).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);
        std::fs::write(
            claude_dir.join("sessions/mine.json"),
            json!({
                "pid": std::process::id(),
                "sessionId": "s-mine-1",
                "cwd": "/work/orders",
                "name": "ABC-101-orders-mine",
                "status": "idle",
                "messagingSocketPath": path.join("mine.sock").display().to_string(),
                "startedAt": T0 * 1000,
                "updatedAt": (T0 + 5) * 1000
            })
            .to_string(),
        )
        .unwrap();

        let mine = Record {
            kind: Kind::Mine,
            key: prw_sessions::SessionKey::parse("ABC-101"),
            conversation: "s-mine-1".parse().ok(),
            state: "working".into(),
            began: T0,
            ..Record::new("ABC-101-orders-mine".parse().unwrap())
        };
        Record::claim(&mut conn, &mine, false).unwrap();

        plan_ticket(&mut conn, &reg, "ABC-101");
        put_pr(&conn, "orders#206", "ABC-101", true, "me", false);

        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions.expect_end().returning(|_| Ok(()));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let mut claude = MockProvider::new();
        claude
            .expect_message()
            .times(1)
            .withf(|_, prompt, _| {
                prompt.contains("ABC-101")
                    && prompt.contains("#206")
                    && prompt.contains("ticket-workflow claim-ticket ABC-101")
            })
            .returning(|_, _, _| Ok("SENT".into()));
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };

        claims
            .claim(
                &reg,
                &mut conn,
                "ABC-101",
                Holder::Session(mysession::BY.into()),
                T0,
            )
            .unwrap();

        claims.unclaim(&reg, &mut conn, "ABC-101", T0 + 60).unwrap();

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn story_unclaim_skips_subtask_with_own_claim_and_subtask_reclaim_restores_hold() {
        let rows = json!({
            "rows": [
                {
                    "key": "STORY-1",
                    "title": "Parent story",
                    "mine": true,
                    "subtask": false,
                    "category": "indeterminate",
                    "components": []
                },
                {
                    "key": "SUB-2",
                    "title": "First subtask",
                    "mine": true,
                    "subtask": true,
                    "parent": {"key": "STORY-1"},
                    "category": "indeterminate",
                    "components": []
                },
                {
                    "key": "SUB-3",
                    "title": "Second subtask",
                    "mine": true,
                    "subtask": true,
                    "parent": {"key": "STORY-1"},
                    "category": "indeterminate",
                    "components": []
                }
            ]
        });
        let (path, dir, mut conn, reg) = env("story-subtask-take", &rows);
        let claude_dir = path.join("claude");
        std::fs::create_dir_all(claude_dir.join("sessions")).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);
        std::fs::write(
            claude_dir.join("sessions/sub2.json"),
            json!({
                "pid": std::process::id(),
                "sessionId": "s-sub2",
                "cwd": "/work/orders",
                "name": "SUB-2-orders",
                "status": "idle",
                "startedAt": T0 * 1000,
                "updatedAt": (T0 + 5) * 1000
            })
            .to_string(),
        )
        .unwrap();

        plan_ticket(&mut conn, &reg, "SUB-2");
        plan_ticket(&mut conn, &reg, "SUB-3");
        put_pr(&conn, "orders#206", "SUB-2", true, "me", false);
        put_pr(&conn, "orders#207", "SUB-3", true, "me", false);

        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions.expect_end().returning(|_| Ok(()));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let claims = Claims {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
        };

        claims
            .claim(&reg, &mut conn, "STORY-1", Holder::Terminal, T0)
            .unwrap();
        claims
            .claim(&reg, &mut conn, "SUB-3", Holder::Terminal, T0)
            .unwrap();

        claims.unclaim(&reg, &mut conn, "STORY-1", T0 + 60).unwrap();

        assert!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "STORY-1")
                .unwrap()
                .is_some(),
            "story has TAKEN"
        );
        assert!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "orders#206")
                .unwrap()
                .is_some(),
            "unclaimed subtask PR has TAKEN"
        );
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "SUB-3")
                .unwrap(),
            None,
            "claimed subtask is not taken"
        );
        assert_eq!(
            keep::Keep::on(&conn)
                .note_get(prw_pr::autofix::TAKEN, "orders#207")
                .unwrap(),
            None,
            "claimed subtask PR is not taken"
        );

        claims
            .claim(
                &reg,
                &mut conn,
                "SUB-2",
                Holder::Session("SUB-2-orders".into()),
                T0 + 120,
            )
            .unwrap();

        let sub_2: TicketKey = "SUB-2".parse().unwrap();
        let story_1: TicketKey = "STORY-1".parse().unwrap();
        assert!(
            !prw_pr::autofix::FixOwner::took_ticket(&conn, Some(&sub_2)),
            "claimed subtask is no longer took_ticket even with story TAKEN"
        );
        assert_eq!(
            prw_sessions::owner::Owner::of("orders#206", Some(&sub_2), "SUB-2-branch", None)
                .session(&conn, &dir)
                .as_deref(),
            Some("SUB-2-orders")
        );
        assert!(
            prw_pr::autofix::FixOwner::took_ticket(&conn, Some(&story_1)),
            "story TAKEN stays set"
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
