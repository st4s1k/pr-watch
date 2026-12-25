use super::*;
use prw_types::statedir::StateDir;

mod reads {
    use super::*;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::store::Db;
    use serde_json::json;

    fn go(conn: &mut Db, reg: &Registry, key: &str, events: &[&str]) {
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

    fn with_flow<R>(
        state_dir: &StateDir,
        reg: &Registry,
        now: i64,
        f: impl FnOnce(&Flow<'_>) -> R,
    ) -> R {
        let parts = crate::runparts::RunParts::new();
        let run = parts.run(state_dir, None);
        f(&Flow {
            run: &run,
            reg,
            now,
        })
    }

    #[test]
    fn the_check_over_the_reads_of_2026_12_04() {
        let path = prw_types::fresh_dir("prw-flow-reads");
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
            "API-8170",
            &["plan", "written", "build_it", "test"],
        );
        go(&mut conn, &reg, "API-8171", &["plan"]);
        with_flow(&state_dir, &reg, 1_000_000, |flow| {
            let step = |conn: &Db, key: &str| Ticket::of(conn, key).kept_state().map(String::from);
            let read = |conn: &mut Db, mine: bool| {
                let rows = [row("API-8170", mine)];
                let refs: Vec<&Value> = rows.iter().collect();
                flow.pass(conn, &refs, false)
            };
            for mine in [true, false, true] {
                assert_eq!(read(&mut conn, mine), Vec::<String>::new());
                assert_eq!(step(&conn, "API-8170").as_deref(), Some("test"));
            }
            assert_eq!(read(&mut conn, false), Vec::<String>::new());
            let lines = read(&mut conn, false);
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert_eq!(step(&conn, "API-8170").as_deref(), Some("not_yours"));

            let picture = prw_pr::picture::Picture {
                mine: true,
                ticket: "API-8171".parse().ok(),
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
            let rows = [row("API-8171", true)];
            let refs: Vec<&Value> = rows.iter().collect();
            let lines = flow.pass(&mut conn, &refs, false);
            assert_eq!(step(&conn, "API-8171").as_deref(), Some("pr"), "{lines:?}");
            assert!(
                lines[0].ends_with("a PR of yours is open: #287"),
                "{lines:?}"
            );
        });
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_ticket_stays_at_its_step_while_the_notes_of_its_parts_cannot_be_read() {
        use prw_store::testhelp::TestDb;

        let path = prw_types::fresh_dir("prw-flow-parts-unread");
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        for (key, pr) in [("ABC-1", "ops#1"), ("ABC-2", "ops#2")] {
            go(&mut conn, &reg, key, &["plan", "written", "build_it"]);
            let picture = prw_pr::picture::Picture {
                mine: true,
                ticket: key.parse().ok(),
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(&conn)
                .put_picture(
                    prw_pr::engine::PR,
                    pr,
                    1_000_000,
                    &serde_json::to_string(&picture).unwrap(),
                )
                .unwrap();
        }
        prw_store::keep::Keep::on(&conn)
            .note_put("ticket-part", "ABC-1@web", r#"{"built":true}"#)
            .unwrap();
        TestDb::hide_note(&conn, "ticket-part", "ABC-1@web").unwrap();

        let rows = [row("ABC-1", true), row("ABC-2", true)];
        let refs: Vec<&Value> = rows.iter().collect();
        let lines = with_flow(&state_dir, &reg, 1_000_000, |flow| {
            flow.pass(&mut conn, &refs, false)
        });

        assert_eq!(Ticket::of(&conn, "ABC-1").step(), Some(Step::Build));
        assert_eq!(Ticket::of(&conn, "ABC-2").step(), Some(Step::Pr));
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].starts_with(
                "the notes on tickets' parts cannot be read: ABC-1 stays where it is in this check ("
            ),
            "{lines:?}"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_ticket_at_plan_with_an_ended_session_and_no_code_moves() {
        let path = std::env::temp_dir().join(format!("prw-flow-no-code-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let state_dir = StateDir::new(path.clone());
        let plan = |key: &str, text: &str| {
            let work = state_dir.ticket_work(&key.parse().unwrap());
            std::fs::create_dir_all(&work).unwrap();
            std::fs::write(work.join("plan.md"), text).unwrap();
        };
        let yours = "## Steps\n\n- You: Sign the form\n";
        plan("ABC-12", yours);
        plan("ABC-13", yours);
        plan("ABC-14", "## Steps\n\n- Agent: Build it\n");
        plan("ABC-15", yours);
        plan("ABC-16", yours);
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        for key in ["ABC-12", "ABC-13", "ABC-14", "ABC-16"] {
            go(&mut conn, &reg, key, &["plan"]);
        }
        go(&mut conn, &reg, "ABC-15", &["plan", "written"]);
        crate::work::Work {
            repo: "ops".into(),
            folder: String::new(),
            branch: "ABC-16-fix".into(),
        }
        .keep(&mut conn, "ABC-16")
        .unwrap();
        let id: prw_types::SessionId = "ABC-13-plan".parse().unwrap();
        let live = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Plan,
            key: prw_sessions::SessionKey::parse("ABC-13"),
            host: Some(id.clone()),
            ..prw_sessions::record::Record::new(id)
        };
        prw_sessions::record::Record::claim(&mut conn, &live, false).unwrap();
        let rows = ["ABC-12", "ABC-13", "ABC-14", "ABC-15", "ABC-16"].map(|key| row(key, true));
        let refs: Vec<&Value> = rows.iter().collect();
        let lines = with_flow(&state_dir, &reg, 1_000_010, |flow| {
            flow.pass(&mut conn, &refs, false)
        });
        assert_eq!(
            lines,
            [
                "ABC-12: plan → local: its plan has no step for an agent",
                "ABC-15: plan_ready → local: its plan has no step for an agent"
            ]
        );
        for (key, step) in [
            ("ABC-12", "local"),
            ("ABC-13", "plan"),
            ("ABC-14", "plan"),
            ("ABC-15", "local"),
            ("ABC-16", "plan"),
        ] {
            assert_eq!(Ticket::of(&conn, key).kept_state(), Some(step), "{key}");
        }
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_no_code_ticket_at_done_still_in_to_do_is_not_reopened_while_reopened_or_code_is() {
        let path = std::env::temp_dir().join(format!("prw-flow-done-todo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let state_dir = StateDir::new(path.clone());
        let write_file = |key: &str, name: &str, text: &str| {
            let work = state_dir.ticket_work(&key.parse().unwrap());
            std::fs::create_dir_all(&work).unwrap();
            std::fs::write(work.join(name), text).unwrap();
        };
        let yours = "## Steps\n\n- You: Sign the form\n";
        let local_pass =
            json!({"parts": [{"part": "Sign the form", "result": "pass", "why": "ok"}]})
                .to_string();
        for key in ["ABC-12", "ABC-13"] {
            write_file(key, "plan.md", yours);
            write_file(key, "local.json", &local_pass);
        }
        write_file("ABC-14", "plan.md", "## Steps\n\n- Agent: Build it\n");

        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        for key in ["ABC-12", "ABC-13"] {
            go(&mut conn, &reg, key, &["plan", "by_hand", "worked"]);
            Call {
                tbl: TABLE,
                key,
                event: "in_jira",
                by: "check",
                version: None,
                why: Some("done"),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }
        go(
            &mut conn,
            &reg,
            "ABC-14",
            &["plan", "written", "build_it", "test", "pr_opened"],
        );
        for (event, by) in [
            ("merged", "check"),
            ("delivered", "session:b"),
            ("in_jira", "check"),
        ] {
            Call {
                tbl: TABLE,
                key: "ABC-14",
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }

        let jira = |key: &str, status: &str| json!({"key": key, "title": "t", "mine": true, "components": [], "status": status, "category": "new"});
        let rows = [
            jira("ABC-12", "To Do"),
            jira("ABC-13", "Reopened"),
            jira("ABC-14", "To Do"),
        ];
        let refs: Vec<&Value> = rows.iter().collect();
        let lines = with_flow(&state_dir, &reg, 1_000_010, |flow| {
            flow.pass(&mut conn, &refs, false)
        });
        assert!(
            lines.iter().all(|line| !line.contains("ABC-12")),
            "{lines:?}"
        );
        assert_eq!(Ticket::of(&conn, "ABC-12").kept_state(), Some("done"));
        assert_eq!(Ticket::of(&conn, "ABC-13").kept_state(), Some("plan"));
        assert_eq!(Ticket::of(&conn, "ABC-14").kept_state(), Some("plan"));
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_done_ticket_reopened_in_jira_goes_back_to_plan_and_to_done_when_closed_again() {
        let path = prw_types::fresh_dir("prw-flow-reopened-closed");
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        let keys = ["PRJ-1", "PRJ-2"];
        let claimed = json!({"by": "the board", "at": "2026-11-02T09:00:00Z"});
        prw_store::keep::Keep::on(&conn)
            .note_put(prw_store::claimed::NOTE, "PRJ-2", &claimed.to_string())
            .unwrap();
        for key in keys {
            go(&mut conn, &reg, key, &["plan"]);
        }

        for (at, status, category, step) in [
            (1_000_010, "Closed", read::DONE, "done"),
            (1_000_020, "Reopened", "new", "plan"),
            (1_000_030, "Closed", read::DONE, "done"),
        ] {
            let rows = keys.map(|key| {
                json!({"key": key, "title": "t", "mine": true, "components": [],
                    "status": status, "category": category})
            });
            let refs: Vec<&Value> = rows.iter().collect();
            with_flow(&state_dir, &reg, at, |flow| {
                flow.pass(&mut conn, &refs, false);
            });
            for key in keys {
                assert_eq!(
                    Ticket::of(&conn, key).kept_state(),
                    Some(step),
                    "{key}: Jira says {status}"
                );
            }
        }
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn jira_done_ends_a_ticket_at_every_kind_of_step() {
        let path = prw_types::fresh_dir("prw-flow-done");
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
        go(&mut conn, &reg, "PRJ-7", &["plan", "written", "by_hand"]);
        prw_store::door::ParkedLine {
            tbl: TABLE,
            key: "PRJ-7",
            line: "the watch looked at it",
        }
        .park(&mut conn)
        .unwrap();

        let story = |key: &str, category: &str| json!({"key": key, "title": "A story", "mine": true, "components": [], "category": category, "status": category});
        let rows = [
            story("PRJ-1", read::DONE),
            story("PRJ-2", read::DONE),
            story("PRJ-3", read::DONE),
            story("PRJ-4", read::DONE),
            story("PRJ-5", read::DONE),
            story("PRJ-6", read::PROGRESS),
            story("PRJ-7", read::DONE),
        ];
        let refs: Vec<&Value> = rows.iter().collect();
        with_flow(&state_dir, &reg, 1_000_010, |flow| {
            flow.pass(&mut conn, &refs, false);
        });

        for key in ["PRJ-1", "PRJ-2", "PRJ-3", "PRJ-4", "PRJ-5", "PRJ-7"] {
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

    #[test]
    fn reopened_ticket_whose_fix_pr_closed_unmerged_goes_to_over_and_merged_goes_to_finishing() {
        let path = prw_types::fresh_dir("prw-flow-reopen");
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());

        let setup_ticket = |conn: &mut Db, key: &str, new_pr_key: &str, new_merged: bool| {
            for (event, by, t) in [
                ("plan", "session:p", 100),
                ("written", "session:p", 110),
                ("build_it", "you", 120),
                ("test", "session:b", 130),
                ("pr_opened", "session:b", 140),
                ("merged", "check", 150),
                ("delivered", "session:b", 155),
                ("in_jira", "check", 160),
                ("reopened", "check", 900),
                ("written", "session:p2", 950),
                ("build_it", "you", 960),
                ("test", "session:b2", 970),
                ("pr_opened", "session:b2", 980),
            ] {
                Call {
                    tbl: TABLE,
                    key,
                    event,
                    by,
                    version: None,
                    why: Some(event),
                    job_kind: None,
                }
                .send(conn, &reg, t)
                .unwrap();
            }
            let old_key = format!("orders#{}", if key == "PRJ-4" { 167 } else { 177 });
            let old_pic = prw_pr::picture::Picture {
                mine: true,
                ticket: key.parse().ok(),
                merged: true,
                closed: true,
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(conn)
                .put_picture(
                    prw_pr::engine::PR,
                    &old_key,
                    150,
                    &serde_json::to_string(&old_pic).unwrap(),
                )
                .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
                    prw_store::store::params![prw_pr::engine::PR, &old_key, 150],
                )
            })
            .unwrap();
            let new_pic = prw_pr::picture::Picture {
                mine: true,
                ticket: key.parse().ok(),
                merged: new_merged,
                closed: true,
                ..prw_pr::picture::Picture::default()
            };
            let new_state = if new_merged { "merged" } else { "closed" };
            prw_store::keep::Keep::on(conn)
                .put_picture(
                    prw_pr::engine::PR,
                    new_pr_key,
                    1100,
                    &serde_json::to_string(&new_pic).unwrap(),
                )
                .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', ?3)",
                    prw_store::store::params![prw_pr::engine::PR, new_pr_key, new_state, 1100],
                )
            })
            .unwrap();
        };

        setup_ticket(&mut conn, "PRJ-4", "orders#168", false);
        setup_ticket(&mut conn, "PRJ-5", "orders#178", true);

        let rows = [row("PRJ-4", true), row("PRJ-5", true)];
        let refs: Vec<&Value> = rows.iter().collect();
        with_flow(&state_dir, &reg, 1200, |flow| {
            flow.pass(&mut conn, &refs, false);
        });

        assert_eq!(Ticket::of(&conn, "PRJ-4").kept_state(), Some("over"));
        assert_eq!(Ticket::of(&conn, "PRJ-5").kept_state(), Some("finishing"));
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    mod over {
        use super::*;
        use prw_pr::pr::Pr as PrState;
        use prw_types::PrKey;

        const OLD: &str = "orders#167";
        const NEW: &str = "orders#168";

        struct ClosedPr {
            path: std::path::PathBuf,
            state_dir: StateDir,
            conn: Db,
            reg: Registry,
        }

        impl ClosedPr {
            fn at_over(name: &str) -> Self {
                let path = prw_types::fresh_dir(&format!("prw-flow-over-{name}"));
                let state_dir = StateDir::new(path.clone());
                let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
                let mut reg = Registry::default();
                reg.add(table_of::<Step>());
                go(
                    &mut conn,
                    &reg,
                    "PRJ-1",
                    &["plan", "written", "build_it", "test", "pr_opened"],
                );
                let mut world = Self {
                    path,
                    state_dir,
                    conn,
                    reg,
                };
                world.pr(OLD, PrState::Closed);
                assert_eq!(world.pass(), ["PRJ-1: pr → over: its last PR closed"]);
                world
            }

            fn pr(&mut self, key: &str, state: PrState) {
                let picture = prw_pr::picture::Picture {
                    mine: true,
                    ticket: "PRJ-1".parse().ok(),
                    merged: state == PrState::Merged,
                    closed: matches!(state, PrState::Merged | PrState::Closed),
                    ..prw_pr::picture::Picture::default()
                };
                prw_store::keep::Keep::on(&self.conn)
                    .put_picture(
                        prw_pr::engine::PR,
                        key,
                        1_000_000,
                        &serde_json::to_string(&picture).unwrap(),
                    )
                    .unwrap();
                self.conn
                    .write(|tx| {
                        tx.exec(
                            "INSERT OR REPLACE INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, 1000000, 'check', 'test')",
                            prw_store::store::params![prw_pr::engine::PR, key, state.id()],
                        )
                    })
                    .unwrap();
            }

            fn pass(&mut self) -> Vec<String> {
                let Self {
                    state_dir,
                    conn,
                    reg,
                    ..
                } = self;
                let rows = [row("PRJ-1", true)];
                let refs: Vec<&Value> = rows.iter().collect();
                with_flow(state_dir, reg, 1_000_000, |flow| {
                    flow.pass(conn, &refs, false)
                })
            }

            fn step(&self) -> Option<Step> {
                Ticket::of(&self.conn, "PRJ-1").step()
            }
        }

        impl Drop for ClosedPr {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }

        #[test]
        fn a_new_pr_or_the_old_one_reopened_takes_the_ticket_to_pr_and_its_merge_to_finishing() {
            for (name, key) in [("new", NEW), ("reopened", OLD)] {
                let number = key.parse::<PrKey>().unwrap().number();
                let mut world = ClosedPr::at_over(name);
                world.pr(key, PrState::WaitsForApproval);
                assert_eq!(
                    world.pass(),
                    [format!(
                        "PRJ-1: over → pr: a PR of yours is open: #{number}"
                    )]
                );
                assert_eq!(world.step(), Some(Step::Pr), "{name}");
                assert_eq!(world.pass(), Vec::<String>::new(), "{name}: stays at PR");
                world.pr(key, PrState::Merged);
                world.pass();
                assert_eq!(world.step(), Some(Step::Finishing), "{name}");
            }
        }

        #[test]
        fn the_new_pr_closed_too_takes_the_ticket_back_to_over_and_it_stays_there() {
            let mut world = ClosedPr::at_over("closed-too");
            world.pr(NEW, PrState::WaitsForApproval);
            world.pass();
            assert_eq!(world.step(), Some(Step::Pr));
            world.pr(NEW, PrState::Closed);
            assert_eq!(world.pass(), ["PRJ-1: pr → over: its last PR closed"]);
            assert_eq!(world.pass(), Vec::<String>::new());
            assert_eq!(world.step(), Some(Step::Over));
        }
    }

    mod second_repo {
        use super::*;
        use crate::work::Work;

        const PLAN: &str = "Repo: orders\nAlso in: payments: update webhook\n";

        struct TwoRepos {
            path: std::path::PathBuf,
            state_dir: StateDir,
            conn: Db,
            reg: Registry,
        }

        impl TwoRepos {
            fn at_pr(name: &str, plan: &str) -> Self {
                let path = prw_types::fresh_dir(&format!("prw-flow-two-repos-{name}"));
                let state_dir = StateDir::new(path.clone());
                std::fs::write(
                    state_dir.config(),
                    json!({"me": "me", "repos": [
                        {"repo": "acme/orders", "name": "orders"},
                        {"repo": "acme/payments", "name": "payments"}
                    ]})
                    .to_string(),
                )
                .unwrap();
                let work = state_dir.ticket_work(&"PRJ-1".parse().unwrap());
                std::fs::create_dir_all(&work).unwrap();
                std::fs::write(work.join("plan.md"), plan).unwrap();
                let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
                let mut reg = Registry::default();
                reg.add(table_of::<Step>());
                go(
                    &mut conn,
                    &reg,
                    "PRJ-1",
                    &["plan", "written", "build_it", "test", "pr_opened"],
                );
                Work {
                    repo: "orders".into(),
                    folder: String::new(),
                    branch: String::new(),
                }
                .keep(&mut conn, "PRJ-1")
                .unwrap();
                let two = Self {
                    path,
                    state_dir,
                    conn,
                    reg,
                };
                two.pr("orders#167", true);
                two
            }

            fn pr(&self, key: &str, merged: bool) {
                let picture = prw_pr::picture::Picture {
                    mine: true,
                    ticket: "PRJ-1".parse().ok(),
                    merged,
                    closed: merged,
                    ..prw_pr::picture::Picture::default()
                };
                prw_store::keep::Keep::on(&self.conn)
                    .put_picture(
                        prw_pr::engine::PR,
                        key,
                        1_000_000,
                        &serde_json::to_string(&picture).unwrap(),
                    )
                    .unwrap();
            }

            fn note(&self, note: &Value) {
                prw_store::keep::Keep::on(&self.conn)
                    .note_put("ticket-part", "PRJ-1@payments", &note.to_string())
                    .unwrap();
            }

            fn step_after_a_pass(&mut self) -> Option<String> {
                let Self {
                    state_dir,
                    conn,
                    reg,
                    ..
                } = self;
                let rows = [row("PRJ-1", true)];
                let refs: Vec<&Value> = rows.iter().collect();
                with_flow(state_dir, reg, 1_000_000, |flow| {
                    flow.pass(conn, &refs, false);
                });
                Ticket::of(conn, "PRJ-1").step_word()
            }
        }

        impl Drop for TwoRepos {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }

        #[test]
        fn a_ticket_waits_at_pr_until_its_second_repo_pr_merged_too() {
            let mut two = TwoRepos::at_pr("waits", PLAN);
            let sid: prw_types::SessionId = "PRJ-1-payments-build".parse().unwrap();
            let part = Record {
                kind: prw_core::session::Kind::Build,
                key: prw_sessions::SessionKey::parse("PRJ-1@payments"),
                host: Some(sid.clone()),
                ..Record::new(sid)
            };
            Record::claim(&mut two.conn, &part, false).unwrap();
            two.note(&json!({"built": true, "ended": ""}));

            assert_eq!(two.step_after_a_pass().as_deref(), Some("pr"));
            two.pr("payments#31", false);
            assert_eq!(two.step_after_a_pass().as_deref(), Some("pr"));
            two.pr("payments#31", true);
            assert_eq!(two.step_after_a_pass().as_deref(), Some("finishing"));
        }

        #[test]
        fn a_part_that_holds_nothing_lets_the_ticket_go_on() {
            for (name, plan, stuck) in [
                ("stuck", PLAN, true),
                ("line-gone", "Repo: orders\n", false),
                (
                    "not-watched",
                    "Repo: orders\nAlso in: ops: add a flag\n",
                    false,
                ),
                (
                    "own-repo",
                    "Repo: orders\nAlso in: orders: add a flag\n",
                    false,
                ),
            ] {
                let mut two = TwoRepos::at_pr(name, plan);
                two.note(&json!({"built": true, "ended": "", "stuck": stuck}));
                assert_eq!(
                    two.step_after_a_pass().as_deref(),
                    Some("finishing"),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn deferring_a_subtask_behind_siblings_unblocks_the_sibling_on_next_flow_check() {
        let path = prw_types::fresh_dir("prw-flow-waits-for");
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());

        let data = json!({
            "site": "https://j.test",
            "meId": "me-id",
            "rows": [
                {"key": "API-10", "title": "Story", "status": "In Progress", "category": "indeterminate", "subtask": false, "mine": true},
                {"key": "API-11", "title": "Sub 1", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-12", "title": "Sub 2", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-13", "title": "Sub 3", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}}
            ],
            "family": []
        });
        crate::read::Read::keep(&mut conn, std::sync::Arc::new(data.clone()));

        go(&mut conn, &reg, "API-11", &["read"]);
        go(&mut conn, &reg, "API-12", &["wait"]);
        go(&mut conn, &reg, "API-13", &["wait"]);

        let parts = crate::runparts::RunParts::new();
        let run = parts.run(&state_dir, None);
        crate::words::Words {
            session: "API-11-plan",
            key: "API-11",
        }
        .waits_for(&reg, &mut conn, &run, &["API-12", "API-13"], 1_000_010)
        .unwrap();

        let rows = crate::read::all(&data);
        let children = Children::of(&rows);
        let steps = Ticket::with_steps(&conn, &rows);
        let needs = Needs::of(&conn, &rows);
        assert_eq!(needs.blocker(&children, &steps, "API-12"), None);
        assert_eq!(needs.blocker(&children, &steps, "API-11"), Some("API-12"));

        let live = Record::live(&conn).unwrap_or_default();
        let listing = Listing::Read {
            named: std::collections::BTreeMap::new(),
            failed: Vec::new(),
        };
        with_flow(&state_dir, &reg, 1_000_020, |flow| {
            flow.pass_on(
                &mut conn,
                &prw_pr::pictureshelf::PictureShelf::new(),
                &live,
                &rows,
                true,
                &listing,
            )
            .unwrap();
        });
        assert_eq!(Ticket::of(&conn, "API-12").step(), Some(Step::Plan));
        assert_eq!(Ticket::of(&conn, "API-11").step(), Some(Step::Waits));
        assert_eq!(Ticket::of(&conn, "API-13").step(), Some(Step::Waits));

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    mod origin {
        use super::*;
        use crate::listing::Listing;
        use std::collections::BTreeMap;

        struct Watched {
            path: std::path::PathBuf,
            state_dir: StateDir,
            conn: Db,
            reg: Registry,
        }

        impl Watched {
            fn new(name: &str) -> Self {
                let path = prw_types::fresh_dir(&format!("prw-flow-origin-{name}"));
                let state_dir = StateDir::new(path.clone());
                std::fs::write(
                    state_dir.config(),
                    json!({"me": "me", "repos": [
                        {"repo": "acme/orders", "name": "orders"},
                        {"repo": "acme/billing", "name": "billing"}
                    ]})
                    .to_string(),
                )
                .unwrap();
                let conn = prw_store::store::open(&state_dir.db()).unwrap();
                let mut reg = Registry::default();
                reg.add(table_of::<Step>());
                Self {
                    path,
                    state_dir,
                    conn,
                    reg,
                }
            }

            fn follow(&mut self, key: &str, listing: &Listing) -> Vec<String> {
                let rows = [json!({
                    "key": key, "title": "t", "mine": true, "components": [],
                    "status": "In Progress", "subtask": true, "parent": {"key": "PRJ-20"}
                })];
                let refs: Vec<&Value> = rows.iter().collect();
                let shelf = prw_pr::pictureshelf::PictureShelf::new();
                let Self {
                    state_dir,
                    conn,
                    reg,
                    ..
                } = self;
                with_flow(state_dir, reg, 1_000_010, |flow| {
                    flow.passes(conn, &shelf, &[], &refs, &[], listing)
                })
            }

            fn data(key: &str) -> Value {
                json!({"rows": [{
                    "key": key, "title": "t", "mine": true, "components": [],
                    "status": "In Progress", "subtask": true, "parent": {"key": "PRJ-20"}
                }]})
            }

            fn check(&mut self, key: &str) -> Vec<String> {
                let Self {
                    state_dir,
                    conn,
                    reg,
                    ..
                } = self;
                with_flow(state_dir, reg, 1_000_010, |flow| {
                    flow.follow_on(
                        conn,
                        &Self::data(key),
                        &prw_pr::pictureshelf::PictureShelf::new(),
                        &[],
                        &listed(&[], &[]),
                    )
                })
            }

            fn check_without(&mut self, table: &str, key: &str) -> Vec<String> {
                use prw_store::testhelp::TestDb;
                let (db, gone) = (self.state_dir.db(), format!("{table}_gone"));
                TestDb::rename_table(&db, table, &gone).unwrap();
                let lines = self.check(key);
                TestDb::rename_table(&db, &gone, table).unwrap();
                lines
            }

            fn step(&self, key: &str) -> Option<String> {
                Ticket::of(&self.conn, key).kept_state().map(String::from)
            }
        }

        impl Drop for Watched {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }

        fn listed(named: &[(&str, &str)], failed: &[&str]) -> Listing {
            let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (key, line) in named {
                by_key
                    .entry((*key).to_string())
                    .or_default()
                    .push((*line).to_string());
            }
            Listing::Read {
                named: by_key,
                failed: failed.iter().map(|one| (*one).to_string()).collect(),
            }
        }

        #[test]
        fn a_waiting_subtask_named_by_a_branch_the_check_listed_goes_to_not_yours_with_no_host_to_ask(
        ) {
            let mut watched = Watched::new("waits");
            go(&mut watched.conn, &watched.reg, "PRJ-21", &["wait"]);
            let listing = listed(&[("PRJ-21", "orders: feat/PRJ-21-void")], &[]);

            let lines = watched.follow("PRJ-21", &listing);

            assert_eq!(watched.step("PRJ-21").as_deref(), Some("not_yours"));
            assert_eq!(
                lines,
                ["PRJ-21: waits → not_yours: PRJ-21: someone is on it, a branch on origin names it (orders: feat/PRJ-21-void)"]
            );
        }

        #[test]
        fn a_ticket_not_yours_that_no_listed_branch_names_goes_back_to_plan_with_no_host_to_ask() {
            let mut watched = Watched::new("nobody");
            go(
                &mut watched.conn,
                &watched.reg,
                "PRJ-22",
                &["plan", "claimed"],
            );
            let listing = listed(&[("PRJ-9", "orders: feat/PRJ-9")], &[]);

            let lines = watched.follow("PRJ-22", &listing);

            assert_eq!(watched.step("PRJ-22").as_deref(), Some("plan"));
            assert_eq!(
                lines.first().map(String::as_str),
                Some("PRJ-22: not_yours → plan: it is yours in Jira again"),
                "{lines:?}"
            );
            assert!(
                lines[1].starts_with(
                    "PRJ-22: its plan did not start: PRJ-22: its branches on origin cannot be read"
                ),
                "the plan's start still asks GitHub itself: {lines:?}"
            );
        }

        #[test]
        fn a_listing_that_failed_this_check_keeps_the_ticket_where_it_is() {
            let mut watched = Watched::new("failed");
            go(
                &mut watched.conn,
                &watched.reg,
                "PRJ-23",
                &["plan", "claimed"],
            );
            let listing = listed(&[], &["billing: GitHub said no"]);

            let lines = watched.follow("PRJ-23", &listing);

            assert_eq!(watched.step("PRJ-23").as_deref(), Some("not_yours"));
            let stays = "PRJ-23: stays where it is: PRJ-23: its branches on origin cannot be read: billing: GitHub said no";
            assert_eq!(lines, [stays, stays]);
        }

        const CLAIMED_ROW: &str = "PRJ-24";
        const GOOD: &str = r#"{"by": "a terminal", "at": "2026-11-19T14:02:00Z"}"#;

        fn not_yours(name: &str, claim: Option<(&str, &str)>) -> Watched {
            let mut watched = Watched::new(name);
            go(
                &mut watched.conn,
                &watched.reg,
                CLAIMED_ROW,
                &["plan", "claimed"],
            );
            crate::read::Read::keep(
                &mut watched.conn,
                std::sync::Arc::new(Watched::data(CLAIMED_ROW)),
            );
            if let Some((key, note)) = claim {
                prw_store::keep::Keep::on(&watched.conn)
                    .note_put(prw_store::claimed::NOTE, key, note)
                    .unwrap();
            }
            watched
        }

        #[test]
        fn a_ticket_whose_own_or_storys_claim_cannot_be_read_stays_not_yours() {
            for (name, claimed) in [("own", CLAIMED_ROW), ("story", "PRJ-20")] {
                let mut watched = not_yours(name, Some((claimed, "not json")));

                let lines = watched.check(CLAIMED_ROW);

                assert_eq!(
                    watched.step(CLAIMED_ROW).as_deref(),
                    Some("not_yours"),
                    "{claimed}: {lines:?}"
                );
                assert_eq!(lines, Vec::<String>::new(), "{claimed}");
            }
        }

        #[test]
        fn no_ticket_moves_in_a_check_that_cannot_read_the_claims() {
            let mut watched = not_yours("claims-unread", Some((CLAIMED_ROW, GOOD)));

            let lines = watched.check_without("serve", CLAIMED_ROW);

            assert_eq!(
                watched.step(CLAIMED_ROW).as_deref(),
                Some("not_yours"),
                "{lines:?}"
            );
            assert_eq!(
                lines,
                [
                    "the plans still to start cannot be read: none is started in this check (pr-watch.db: no such table: serve)",
                    "the claims cannot be read: no ticket moves in this check (pr-watch.db: no such table: serve)"
                ]
            );
        }

        #[test]
        fn no_ticket_moves_in_a_check_that_cannot_read_the_pull_requests() {
            let mut watched = not_yours("prs-unread", None);
            let teammates = prw_pr::picture::Picture {
                mine: false,
                author: "teammate".into(),
                ticket: CLAIMED_ROW.parse().ok(),
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(&watched.conn)
                .put_picture(
                    prw_pr::engine::PR,
                    "acme/orders#24",
                    1_000_000,
                    &serde_json::to_string(&teammates).unwrap(),
                )
                .unwrap();

            let lines = watched.check_without("pictures", CLAIMED_ROW);

            assert_eq!(
                watched.step(CLAIMED_ROW).as_deref(),
                Some("not_yours"),
                "{lines:?}"
            );
            assert_eq!(
                lines,
                ["the pull requests cannot be read: no ticket moves in this check (pr-watch.db: no such table: pictures)"]
            );
        }
    }
}
